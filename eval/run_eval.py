#!/usr/bin/env python3
"""Reproducible local ASR & QingYu pipeline evaluation harness (stdlib only)."""

from __future__ import annotations

import argparse
import datetime as dt
import json
import math
import os
import re
import shutil
import statistics
import subprocess
import sys
import tempfile
import time
import urllib.error
import urllib.request
import urllib.parse
from pathlib import Path
from typing import Any, Dict, List, Optional, Tuple


CJK_RE = re.compile(r"[\u4e00-\u9fff\u3400-\u4dbf\uf900-\ufaff]")
TOKEN_RE = re.compile(r"[\u4e00-\u9fff\u3400-\u4dbf\uf900-\ufaff]|[a-z0-9]+(?:[._'-][a-z0-9]+)*")


def tokenize_mixed(text: str) -> List[str]:
    """Mixed CJK-char + ASCII-word tokenizer (lowercased, punctuation ignored)."""
    return TOKEN_RE.findall(text.lower())


def normalize_list_markers(reference: str, text: str, scene: str) -> str:
    """Compare only anchored list markers, never ordinary numbers or version strings."""
    if scene not in ("notes", "general"):
        return text
    for markers in (("第一", "第二", "第三", "第四", "第五"), ("首先", "其次", "最后")):
        found = re.findall(r"(?:^|(?<=[。！？!?；;，,：:\s]))(" + "|".join(markers) + r")(?=[，,、：:\s])", reference)
        if len(found) < 2 or found != list(markers[:len(found)]):
            continue

        def expand(match: re.Match) -> str:
            index = int(match.group(1)) - 1
            return found[index] + "，" if 0 <= index < len(found) else match.group(0)

        return re.sub(r"(?m)^[ \t]*([1-5])\.[ \t]+(?=\S)", expand, text)
    return text


def number_hits(text: str, expected: List[str]) -> int:
    hits = 0
    for value in set(str(v) for v in expected):
        pattern = re.escape(value)
        if value and value[0].isdigit():
            pattern = r"(?<!\d)(?<!\d\.)" + pattern
        if value and value[-1].isdigit():
            pattern += r"(?!\d|\.\d)"
        hits += min(len(re.findall(pattern, text, flags=re.I)), sum(str(v) == value for v in expected))
    return hits


def levenshtein_sdi(ref: List[str], hyp: List[str]) -> Tuple[int, int, int, int]:
    """Returns (substitutions, deletions, insertions, distance)."""
    m, n = len(ref), len(hyp)
    dp = [[0] * (n + 1) for _ in range(m + 1)]
    bt = [[0] * (n + 1) for _ in range(m + 1)]  # 0=ok, 1=sub, 2=del, 3=ins
    for i in range(1, m + 1):
        dp[i][0] = i
        bt[i][0] = 2
    for j in range(1, n + 1):
        dp[0][j] = j
        bt[0][j] = 3
    for i in range(1, m + 1):
        ri = ref[i - 1]
        for j in range(1, n + 1):
            if ri == hyp[j - 1]:
                dp[i][j] = dp[i - 1][j - 1]
                bt[i][j] = 0
            else:
                sub = dp[i - 1][j - 1] + 1
                dele = dp[i - 1][j] + 1
                ins = dp[i][j - 1] + 1
                best = min(sub, dele, ins)
                dp[i][j] = best
                bt[i][j] = 1 if best == sub else (2 if best == dele else 3)
    s = d = ins = 0
    i, j = m, n
    while i > 0 or j > 0:
        op = bt[i][j]
        if op == 0:
            i -= 1
            j -= 1
        elif op == 1:
            s += 1
            i -= 1
            j -= 1
        elif op == 2:
            d += 1
            i -= 1
        else:
            ins += 1
            j -= 1
    return s, d, ins, dp[m][n]


def percentile(values: List[float], p: float) -> Optional[float]:
    if not values:
        return None
    ordered = sorted(values)
    k = (len(ordered) - 1) * (p / 100.0)
    f = math.floor(k)
    c = math.ceil(k)
    if f == c:
        return ordered[int(k)]
    return ordered[f] * (c - k) + ordered[c] * (k - f)


def probe_duration_sec(path: Path) -> Optional[float]:
    ffprobe = shutil.which("ffprobe") or "/opt/homebrew/bin/ffprobe"
    if not os.path.exists(ffprobe):
        return None
    try:
        out = subprocess.check_output(
            [ffprobe, "-v", "error", "-show_entries", "format=duration", "-of", "default=nw=1:nk=1", str(path)],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=10,
        ).strip()
        return float(out)
    except Exception:
        return None


def resource_port(base_url: str, override: Optional[int] = None) -> int:
    if override is not None:
        return override
    url = urllib.parse.urlsplit(base_url)
    return url.port or (443 if url.scheme == "https" else 80)


def find_pid_by_port(port: int) -> Optional[int]:
    try:
        out = subprocess.check_output(
            ["lsof", "-t", "-nP", f"-iTCP:{port}", "-sTCP:LISTEN"],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=5,
        ).strip()
        if not out:
            return None
        return int(out.splitlines()[0])
    except Exception:
        return None


def sample_process_resources(pid: Optional[int]) -> Dict[str, Any]:
    if not pid:
        return {"pid": None}
    info: Dict[str, Any] = {"pid": pid}
    try:
        out = subprocess.check_output(
            ["ps", "-o", "rss=,vsz=,%cpu=,%mem=", "-p", str(pid)],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=5,
        ).strip()
        if out:
            parts = out.split()
            info["rss_mb"] = round(int(parts[0]) / 1024.0, 1)
            info["vsz_mb"] = round(int(parts[1]) / 1024.0, 1)
            info["cpu_pct"] = float(parts[2])
            info["mem_pct"] = float(parts[3])
    except Exception:
        pass
    try:
        fp = subprocess.check_output(
            ["footprint", "-p", str(pid)],
            stderr=subprocess.DEVNULL,
            text=True,
            timeout=10,
        )
        m_total = re.search(r"Footprint:\s+([\d.]+)\s*(KB|MB|GB|B)", fp)
        if m_total:
            info["phys_footprint_mb"] = round(to_mb(float(m_total.group(1)), m_total.group(2)), 1)
        m_io = re.search(r"([\d.]+)\s*(KB|MB|GB|B)\s+[\d.]+\s*\w+\s+[\d.]+\s*\w+\s+\d+\s+IOAccelerator", fp)
        if m_io:
            info["ioaccelerator_mb"] = round(to_mb(float(m_io.group(1)), m_io.group(2)), 1)
    except Exception:
        pass
    return info


def to_mb(val: float, unit: str) -> float:
    u = unit.upper()
    if u == "GB":
        return val * 1024.0
    if u == "MB":
        return val
    if u == "KB":
        return val / 1024.0
    return val / (1024.0 * 1024.0)


class NoRedirect(urllib.request.HTTPRedirectHandler):
    def redirect_request(self, *args, **kwargs):
        return None


def check_local_health(base_url: str) -> Dict[str, Any]:
    try:
        url = urllib.parse.urlsplit(base_url)
        if (url.scheme not in ("http", "https") or url.hostname not in ("localhost", "127.0.0.1", "::1")
                or url.username is not None or url.query or url.fragment):
            return {"ok": False, "error": "本机评测仅允许回环地址"}
        opener = urllib.request.build_opener(urllib.request.ProxyHandler({}), NoRedirect())
        with opener.open(base_url.rstrip("/") + "/health", timeout=5) as resp:
            body = resp.read().strip()
        if body == b"ok":
            with opener.open(base_url.rstrip("/") + "/status", timeout=5) as resp:
                status = json.loads(resp.read())
            ready = (status.get("service") == "tarobot-qwen3-asr"
                     and type(status.get("format")) is int and status["format"] == 1
                     and status.get("exiting") is not True and status.get("modelPresent") is not False)
            return {"ok": ready, "model": "Qwen3-ASR" if ready else ""}
        result = json.loads(body)
        return result if isinstance(result, dict) else {"ok": False}
    except Exception as exc:
        return {"ok": False, "error": str(exc)}


def call_cli_transcribe(cli: Path, audio_path: Path, scene: str, data_dir: Path) -> Tuple[Dict[str, Any], float]:
    t0 = time.perf_counter()
    proc = subprocess.run(
        [str(cli), "transcribe", str(audio_path), "--scene", scene, "--json", "--data-dir", str(data_dir)],
        capture_output=True,
        text=True,
        timeout=60,
    )
    e2e_ms = (time.perf_counter() - t0) * 1000.0
    stdout = proc.stdout.strip()
    if stdout:
        try:
            payload = json.loads(stdout)
            return payload, e2e_ms
        except json.JSONDecodeError:
            pass
    return {"ok": False, "error": proc.stderr.strip() or f"exit={proc.returncode}"}, e2e_ms


def contains_case_insensitive(haystack: str, needle: str) -> bool:
    return needle.lower() in haystack.lower()


def summarize_bucket(rows: List[Dict[str, Any]]) -> Dict[str, Any]:
    ok_rows = [r for r in rows if r["ok"]]
    total_n = sum(r["ref_tokens"] for r in ok_rows)
    raw_err = sum(r["raw_dist"] for r in ok_rows)
    pol_err = sum(r["primary_dist"] for r in ok_rows)
    asr_lats = [r["asr_latency_ms"] for r in ok_rows if r["asr_latency_ms"] is not None]
    e2e_lats = [r["e2e_latency_ms"] for r in ok_rows if r["e2e_latency_ms"] is not None]
    rtfs = [r["rtf"] for r in ok_rows if r["rtf"] is not None]

    term_total = sum(r["term_total"] for r in ok_rows)
    term_raw_hit = sum(r["term_raw_hit"] for r in ok_rows)
    term_pol_hit = sum(r["term_primary_hit"] for r in ok_rows)
    num_total = sum(r["number_total"] for r in ok_rows)
    num_raw_hit = sum(r["number_raw_hit"] for r in ok_rows)
    num_pol_hit = sum(r["number_primary_hit"] for r in ok_rows)
    neg_total = sum(r["negation_total"] for r in ok_rows)
    neg_raw_hit = sum(r["negation_raw_hit"] for r in ok_rows)
    neg_pol_hit = sum(r["negation_primary_hit"] for r in ok_rows)

    return {
        "count": len(rows),
        "ok": len(ok_rows),
        "failed": len(rows) - len(ok_rows),
        "ref_tokens": total_n,
        "raw_mer": round(raw_err / total_n, 4) if total_n else None,
        "primary_mer": round(pol_err / total_n, 4) if total_n else None,
        "asr_p50_ms": round(percentile(asr_lats, 50), 1) if asr_lats else None,
        "asr_p95_ms": round(percentile(asr_lats, 95), 1) if asr_lats else None,
        "asr_mean_ms": round(statistics.mean(asr_lats), 1) if asr_lats else None,
        "e2e_p50_ms": round(percentile(e2e_lats, 50), 1) if e2e_lats else None,
        "e2e_p95_ms": round(percentile(e2e_lats, 95), 1) if e2e_lats else None,
        "rtf_mean": round(statistics.mean(rtfs), 3) if rtfs else None,
        "term_hit_raw": f"{term_raw_hit}/{term_total}",
        "term_hit_primary": f"{term_pol_hit}/{term_total}",
        "number_keep_raw": f"{num_raw_hit}/{num_total}",
        "number_keep_primary": f"{num_pol_hit}/{num_total}",
        "negation_keep_raw": f"{neg_raw_hit}/{neg_total}",
        "negation_keep_primary": f"{neg_pol_hit}/{neg_total}",
    }


def fmt_pct(v: Optional[float]) -> str:
    return "-" if v is None else f"{v * 100:.1f}%"


def fmt_num(v: Optional[float], suffix: str = "") -> str:
    return "-" if v is None else f"{v}{suffix}"


def render_markdown(report: Dict[str, Any]) -> str:
    lines: List[str] = []
    ds_type = report.get("dataset_type", "UNKNOWN")
    lines.append(f"# 清语输入法评测报告 — `{report['label']}`")
    lines.append("")
    if ds_type != "REAL_USER_AUDIO":
        lines.append("> **注意：本报告基于合成语音基线（`{}`），仅用于验证评测脚本可复现性与观察粗粒度短板，不能代表真实人声、真实口音或真实环境噪声的日常体验。**".format(ds_type))
        lines.append("")
    lines.append(f"- 时间：`{report['timestamp']}`")
    lines.append(f"- 清单：`{report['manifest']}`")
    lines.append(f"- 引擎健康：`{json.dumps(report['health'], ensure_ascii=False)}`")
    res_b = report["resources_before"]
    res_a = report["resources_after"]
    lines.append(
        f"- 资源占用（PID `{res_b.get('pid')}`）："
        f"测前 物理内存 `{res_b.get('phys_footprint_mb', '-')} MB`（`IOAccelerator` `{res_b.get('ioaccelerator_mb', '-')} MB`，`ps` RSS `{res_b.get('rss_mb', '-')} MB`）；"
        f"测后 物理内存 `{res_a.get('phys_footprint_mb', '-')} MB`（`IOAccelerator` `{res_a.get('ioaccelerator_mb', '-')} MB`，采样 `%CPU` `{res_a.get('cpu_pct', '-')}%`）"
    )
    lines.append("")
    lines.append("通用与笔记场景中，参考文本的连续分点词和行首数字序号按等价形式计分。逐条明细保留实际输出。")
    lines.append("")
    lines.append("## 分桶汇总")
    lines.append("")
    lines.append("| 分桶 | 成功/总数 | 原始 MER | 整理后 MER | ASR P50 | ASR P95 | 端到端 P50 | 平均 RTF | 专词命中 (原→后) | 数字保留 (原→后) | 否定保留 (原→后) |")
    lines.append("| :--- | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: | :---: |")
    for bucket in list(report["by_category"].keys()) + ["ALL"]:
        s = report["overall"] if bucket == "ALL" else report["by_category"][bucket]
        name = "**合计**" if bucket == "ALL" else f"`{bucket}`"
        lines.append(
            f"| {name} | {s['ok']}/{s['count']} | {fmt_pct(s['raw_mer'])} | {fmt_pct(s['primary_mer'])} | "
            f"{fmt_num(s['asr_p50_ms'], ' ms')} | {fmt_num(s['asr_p95_ms'], ' ms')} | "
            f"{fmt_num(s['e2e_p50_ms'], ' ms')} | {fmt_num(s['rtf_mean'])} | "
            f"{s['term_hit_raw']} → {s['term_hit_primary']} | "
            f"{s['number_keep_raw']} → {s['number_keep_primary']} | "
            f"{s['negation_keep_raw']} → {s['negation_keep_primary']} |"
        )
    lines.append("")
    lines.append("## 逐条明细")
    lines.append("")
    lines.append("| ID | 分桶 | 时长 | 环境/音色 | 状态 | ASR ms | 原始 MER | 整理后 MER | 参考 / 原始识别 / 安全整理 |")
    lines.append("| :--- | :--- | :---: | :--- | :---: | :---: | :---: | :---: | :--- |")
    for r in report["results"]:
        dur = f"{r['duration_sec']:.1f}s" if r.get("duration_sec") else "-"
        if not r["ok"]:
            detail = f"失败: {r.get('error', '')}"
            lines.append(f"| `{r['id']}` | `{r['category']}` | {dur} | {r['environment']} / {r['speaker']} | 失败 | - | - | - | {detail} |")
            continue
        raw_t = r["raw_text"].replace("\n", " ↵ ").replace("|", "\\|")
        pri_t = r["primary_text"].replace("\n", " ↵ ").replace("|", "\\|")
        ref_t = r["reference"].replace("\n", " ↵ ").replace("|", "\\|")
        sugg = len(r.get("suggested_edits", []))
        detail = f"参: {ref_t}<br>原: {raw_t}<br>后: {pri_t}" + (f" *(待确认建议 {sugg} 项)*" if sugg else "")
        lines.append(
            f"| `{r['id']}` | `{r['category']}` | {dur} | {r['environment']} / {r['speaker']} | 成功 | "
            f"{r['asr_latency_ms']} | {fmt_pct(r['raw_mer'])} | {fmt_pct(r['primary_mer'])} | {detail} |"
        )
    lines.append("")
    return "\n".join(lines)


def compare_reports(path_a: Path, path_b: Path) -> None:
    a = json.loads(path_a.read_text(encoding="utf-8"))
    b = json.loads(path_b.read_text(encoding="utf-8"))
    print(f"# 对比: {a['label']} vs {b['label']}\n")
    print(f"| 分桶 | {a['label']} 原始MER | {b['label']} 原始MER | {a['label']} ASR P50 | {b['label']} ASR P50 |")
    print("| :--- | :---: | :---: | :---: | :---: |")
    keys = sorted(set(a["by_category"].keys()) | set(b["by_category"].keys())) + ["ALL"]
    for k in keys:
        sa = a["overall"] if k == "ALL" else a["by_category"].get(k, {})
        sb = b["overall"] if k == "ALL" else b["by_category"].get(k, {})
        print(
            f"| `{k}` | {fmt_pct(sa.get('raw_mer'))} | {fmt_pct(sb.get('raw_mer'))} | "
            f"{fmt_num(sa.get('asr_p50_ms'), ' ms')} | {fmt_num(sb.get('asr_p50_ms'), ' ms')} |"
        )


def main() -> int:
    parser = argparse.ArgumentParser(description="Run reproducible QingYu ASR evaluation.")
    parser.add_argument("--manifest", type=Path, help="Path to evaluation manifest JSON")
    parser.add_argument("--label", default="run", help="Label for this evaluation run")
    parser.add_argument("--cli", type=Path, help="Path to qingyu-cli binary")
    parser.add_argument("--base-url", default="http://127.0.0.1:8412", help="Local ASR base URL for health check")
    parser.add_argument("--port", type=int, help="Resource sampling port (defaults to the port in --base-url)")
    parser.add_argument("--out-prefix", type=Path, help="Output path prefix (writes .json and .md)")
    parser.add_argument("--compare", nargs=2, type=Path, help="Compare two saved result JSON files")
    args = parser.parse_args()

    if args.compare:
        compare_reports(args.compare[0], args.compare[1])
        return 0

    if not args.manifest:
        parser.error("需要提供 --manifest 或 --compare")

    root = Path(__file__).resolve().parent.parent
    cli = args.cli or (root / "dist" / "qingyu-cli")
    if not cli.exists():
        print(f"找不到 CLI：{cli}，请先运行 ./scripts/build-app.sh", file=sys.stderr)
        return 1

    manifest_data = json.loads(args.manifest.read_text(encoding="utf-8"))
    samples = manifest_data.get("samples", [])

    health = check_local_health(args.base_url)
    if not health.get("ok"):
        print("本机服务未就绪，已停止评测", file=sys.stderr)
        return 1
    pid = find_pid_by_port(resource_port(args.base_url, args.port))
    res_before = sample_process_resources(pid)

    results: List[Dict[str, Any]] = []
    with tempfile.TemporaryDirectory(prefix="qingyu-eval-data-") as tmp_data:
        data_dir = Path(tmp_data)
        (data_dir / "settings.json").write_text(json.dumps({"localQwenURL": args.base_url}), encoding="utf-8")
        for sample in samples:
            raw_path = Path(sample["audio_path"])
            audio_path = raw_path if raw_path.is_absolute() else (root / raw_path)
            dur = probe_duration_sec(audio_path)
            scene = sample.get("scene", "general")
            if not audio_path.exists():
                results.append({
                    "id": sample["id"],
                    "category": sample["category"],
                    "speaker": sample.get("speaker", "-"),
                    "environment": sample.get("environment", "-"),
                    "duration_sec": dur,
                    "ok": False,
                    "error": f"音频不存在: {audio_path}",
                })
                continue

            try:
                payload, e2e_ms = call_cli_transcribe(cli, audio_path, scene, data_dir)
            except subprocess.TimeoutExpired:
                payload = {"ok": False, "error": "CLI 超时"}
            if not payload.get("ok"):
                results.append({
                    "id": sample["id"],
                    "category": sample["category"],
                    "speaker": sample.get("speaker", "-"),
                    "environment": sample.get("environment", "-"),
                    "duration_sec": dur,
                    "ok": False,
                    "error": payload.get("error", "unknown"),
                })
                continue

            ref = sample["reference"]
            raw_text = payload["rawText"]
            primary_text = payload["primaryText"]
            ref_toks = tokenize_mixed(ref)
            scored_raw = normalize_list_markers(ref, raw_text, scene)
            scored_primary = normalize_list_markers(ref, primary_text, scene)
            raw_toks = tokenize_mixed(scored_raw)
            pri_toks = tokenize_mixed(scored_primary)
            rs, rd, ri, rdist = levenshtein_sdi(ref_toks, raw_toks)
            ps_, pd, pi, pdist = levenshtein_sdi(ref_toks, pri_toks)
            asr_ms = payload.get("asrLatencyMs")
            rtf = (asr_ms / 1000.0 / dur) if (asr_ms is not None and dur and dur > 0) else None

            exp_terms = sample.get("expected_terms", [])
            exp_nums = sample.get("expected_numbers", [])
            exp_negs = sample.get("expected_negations", [])

            results.append({
                "id": sample["id"],
                "category": sample["category"],
                "speaker": sample.get("speaker", "-"),
                "environment": sample.get("environment", "-"),
                "duration_sec": round(dur, 2) if dur else None,
                "ok": True,
                "reference": ref,
                "raw_text": raw_text,
                "primary_text": primary_text,
                "ref_tokens": len(ref_toks),
                "raw_dist": rdist,
                "raw_sdi": [rs, rd, ri],
                "raw_mer": round(rdist / len(ref_toks), 4) if ref_toks else 0.0,
                "primary_dist": pdist,
                "primary_sdi": [ps_, pd, pi],
                "primary_mer": round(pdist / len(ref_toks), 4) if ref_toks else 0.0,
                "asr_latency_ms": asr_ms,
                "polish_latency_ms": payload.get("polishLatencyMs"),
                "e2e_latency_ms": round(e2e_ms, 1),
                "rtf": round(rtf, 3) if rtf is not None else None,
                "term_total": len(exp_terms),
                "term_raw_hit": sum(1 for t in exp_terms if contains_case_insensitive(raw_text, t)),
                "term_primary_hit": sum(1 for t in exp_terms if contains_case_insensitive(primary_text, t)),
                "number_total": len(exp_nums),
                "number_raw_hit": number_hits(scored_raw, exp_nums),
                "number_primary_hit": number_hits(scored_primary, exp_nums),
                "negation_total": len(exp_negs),
                "negation_raw_hit": sum(1 for t in exp_negs if t in raw_text),
                "negation_primary_hit": sum(1 for t in exp_negs if t in primary_text),
                "applied_edits": payload.get("appliedEdits", []),
                "suggested_edits": payload.get("suggestedEdits", []),
            })
            print(f"  [{sample['category']:15s}] {sample['id']}: ASR={asr_ms}ms MER={results[-1]['raw_mer']*100:.1f}%->{results[-1]['primary_mer']*100:.1f}%", flush=True)

    res_after = sample_process_resources(pid)
    categories: Dict[str, List[Dict[str, Any]]] = {}
    for r in results:
        categories.setdefault(r["category"], []).append(r)

    report = {
        "label": args.label,
        "dataset_type": manifest_data.get("dataset_type", "UNKNOWN"),
        "timestamp": dt.datetime.now(dt.timezone.utc).astimezone().isoformat(timespec="seconds"),
        "manifest": str(args.manifest),
        "health": health,
        "resources_before": res_before,
        "resources_after": res_after,
        "by_category": {k: summarize_bucket(v) for k, v in categories.items()},
        "overall": summarize_bucket(results),
        "results": results,
    }

    md = render_markdown(report)
    if args.out_prefix:
        args.out_prefix.parent.mkdir(parents=True, exist_ok=True)
        args.out_prefix.with_suffix(".json").write_text(json.dumps(report, ensure_ascii=False, indent=2), encoding="utf-8")
        args.out_prefix.with_suffix(".md").write_text(md, encoding="utf-8")
        print(f"==> 已写入: {args.out_prefix.with_suffix('.json')} 与 {args.out_prefix.with_suffix('.md')}")
    else:
        print(md)
    return 0 if results and all(r["ok"] for r in results) else 1


if __name__ == "__main__":
    raise SystemExit(main())
