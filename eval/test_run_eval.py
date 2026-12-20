import unittest
from run_eval import check_local_health, resource_port, normalize_list_markers, number_hits, tokenize_mixed


class EvalTests(unittest.TestCase):
    def test_list_equivalence_without_changing_other_numbers(self):
        ref = "第一，核对 3.14。第二，开会。第三，发布。"
        got = normalize_list_markers(ref, "1. 核对 3.14。\n2. 开会。\n3. 发布。", "notes")
        self.assertEqual(tokenize_mixed(ref), tokenize_mixed(got))
        self.assertEqual(number_hits(got, ["第一", "第二", "第三", "3.14"]), 4)
        wrong = normalize_list_markers(ref, "1. 核对\n3. 开会\n3. 发布", "notes")
        self.assertEqual(number_hits(wrong, ["第一", "第二", "第三"]), 2)

    def test_no_spurious_number_hits(self):
        text = "1. 保留\n2. 原文"
        self.assertEqual(normalize_list_markers("第一名和第二名", text, "notes"), text)
        self.assertEqual(number_hits("13.14 和 18412 及 100%", ["3.14", "8412", "100"]), 1)
        self.assertEqual(number_hits("3.14", ["3", "14"]), 0)

    def test_sample_the_selected_service(self):
        self.assertEqual(resource_port("http://127.0.0.1:18413"), 18413)
        self.assertEqual(resource_port("http://127.0.0.1:8412/"), 8412)
        self.assertEqual(resource_port("https://localhost/api"), 443)
        self.assertEqual(resource_port("http://127.0.0.1:18413", 12345), 12345)

    def test_tarobird_health_needs_matching_status(self):
        import io
        from unittest.mock import patch
        for status, ready in [(b'{"service":"tarobot-qwen3-asr","format":1}', True),
                              (b'{"service":"tarobot-qwen3-asr","format":1,"exiting":true}', False),
                              (b'{}', False)]:
            with patch("urllib.request.build_opener") as make:
                make.return_value.open.side_effect = [io.BytesIO(b"ok"), io.BytesIO(status)]
                self.assertEqual(check_local_health("http://127.0.0.1:8412")["ok"], ready)

    def test_nonlocal_health_check_rejected_before_transport(self):
        self.assertFalse(check_local_health("https://example.invalid")["ok"])
