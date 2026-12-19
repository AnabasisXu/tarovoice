import Foundation

extension ChineseFormatter {
    /// Counts non-whitespace, non-punctuation characters (Unicode letters & numbers)
    /// used for intuitive auto-polish length thresholds (40 / 60 / 100).
    public static func effectiveCharCount(_ text: String) -> Int {
        var count = 0
        for scalar in text.unicodeScalars {
            if CharacterSet.letters.contains(scalar) || CharacterSet.decimalDigits.contains(scalar) {
                count += 1
            }
        }
        return count
    }

    /// Runs only safe alias replacement (without filler removal, self-correction, or enumeration)
    /// and collects up to `maxTerms` lexicon entries that match (directly, by alias, or by exact/fuzzy pinyin).
    public static func prepareForLLM(
        rawText: String,
        entries: [LexiconEntry],
        settings: AppSettings,
        maxTerms: Int = 10
    ) -> (text: String, matchedTerms: [String]) {
        let trimmed = rawText.trimmingCharacters(in: .whitespacesAndNewlines)
        guard !trimmed.isEmpty else { return ("", []) }

        let aliasPlan = collectAliasEdits(in: trimmed, entries: entries)
        let appliedAliases = aliasPlan.map { item -> TextEditItem in
            var copy = item
            copy.applied = !(item.risk == .high && !settings.autoApplyHighRiskEdits)
            return copy
        }
        let prepared = applyingAliases(appliedAliases, to: trimmed)

        var terms: [String] = []
        var seen: Set<String> = []
        func add(_ term: String) {
            let t = term.trimmingCharacters(in: .whitespacesAndNewlines)
            guard !t.isEmpty else { return }
            let key = t.lowercased()
            if seen.insert(key).inserted && terms.count < maxTerms {
                terms.append(t)
            }
        }

        // 1. Terms produced by alias plan (including high-risk alias hits).
        for edit in aliasPlan {
            add(edit.replacement)
        }
        if terms.count >= maxTerms { return (prepared, terms) }

        // 2. Direct substring hits in raw or prepared text.
        let lowerRaw = trimmed.lowercased()
        let lowerPrep = prepared.lowercased()
        for entry in entries where terms.count < maxTerms {
            let term = entry.term.trimmingCharacters(in: .whitespacesAndNewlines)
            guard term.count >= 2 else { continue }
            let lt = term.lowercased()
            if lowerRaw.contains(lt) || lowerPrep.contains(lt) {
                add(term)
            }
        }
        if terms.count >= maxTerms { return (prepared, terms) }

        // 3. Exact or fuzzy pinyin hits (for Chinese proper nouns).
        let textSyllables = PinyinHelper.analyze(prepared).syllables
        let joinedText = " " + textSyllables.joined(separator: " ") + " "
        let fuzzyJoined = settings.enableFuzzyPinyin
            ? " " + textSyllables.map(PinyinHelper.fuzzyNormalize).joined(separator: " ") + " "
            : ""
        for entry in entries where terms.count < maxTerms {
            let term = entry.term.trimmingCharacters(in: .whitespacesAndNewlines)
            guard term.count >= 2 else { continue }
            guard term.unicodeScalars.contains(where: { (0x4E00...0x9FFF).contains($0.value) }) else { continue }
            let sylls = PinyinHelper.analyze(term).syllables
            guard sylls.count >= 2 else { continue }
            let needle = " " + sylls.joined(separator: " ") + " "
            if joinedText.contains(needle) {
                add(term)
                continue
            }
            if settings.enableFuzzyPinyin {
                let fNeedle = " " + sylls.map(PinyinHelper.fuzzyNormalize).joined(separator: " ") + " "
                if fuzzyJoined.contains(fNeedle) {
                    add(term)
                }
            }
        }

        return (prepared, terms)
    }

    /// Relaxed accuracy guard strictly for LLM rewrite outputs.
    /// Returns `nil` when acceptable to apply directly, or a short reason string when downgraded to a candidate.
    public static func llmRewriteQualityNote(from original: String, to replacement: String) -> String? {
        let origTrim = original.trimmingCharacters(in: .whitespacesAndNewlines)
        let repTrim = replacement.trimmingCharacters(in: .whitespacesAndNewlines)
        if repTrim.isEmpty {
            return uiText("润色结果为空")
        }

        let origLen = effectiveCharCount(origTrim)
        let repLen = effectiveCharCount(repTrim)
        if repLen == 0 {
            return uiText("润色结果为空")
        }
        if origLen >= 10 {
            let ratio = Double(repLen) / Double(origLen)
            if ratio < 0.35 || ratio > 1.25 {
                return uiText("字数变化过大，请核对是否遗漏或扩写")
            }
        } else if origLen > 0 {
            let ratio = Double(repLen) / Double(origLen)
            if ratio < 0.2 || repLen > origLen + 8 {
                return uiText("字数变化过大，请核对是否遗漏或扩写")
            }
        }

        let negA = extractNegationCategories(origTrim)
        let negB = extractNegationCategories(repTrim)
        if negA != negB {
            return uiText("涉及否定含义变化，请核对原意")
        }

        let numA = extractNormalizedNumberSet(origTrim)
        let numB = extractNormalizedNumberSet(repTrim)
        if numA != numB {
            return uiText("涉及数字或时间变化，请核对原意")
        }

        return nil
    }

    // MARK: - Negation polarity extraction (idiom-stripped, synonym-normalized)

    private static let negationIdioms: [String] = [
        "不然的话", "要不然", "不然", "不过",
        "可不可以", "要不要", "是不是", "能不能", "会不会", "好不好", "对不对", "行不行", "有没有",
        "不仅如此", "不仅", "不但", "不只", "不光",
        "不管", "不论", "不好意思", "不客气", "不错",
        "差不多吧", "差不多", "不可思议", "不得不", "免不了",
        "不至于", "一不小心", "不妨", "不禁", "不时"
    ]

    private static func extractNegationCategories(_ text: String) -> Set<String> {
        var s = text
        // Strip clause-initial discourse filler "不是，" / "不是说".
        s = replacingRegex(#"(?:^|[。！？!?\n；;，,])\s*不是(?:[，,、：:\s]|说)"#, in: s, with: " ")
        for idiom in negationIdioms {
            s = s.replacingOccurrences(of: idiom, with: " ")
        }
        let pattern = #"千万别|不可以|切勿|请勿|不要|尚未|从未|没有|不能|不可|无法|禁止|并非|不是|不会|别|勿|没|未|无|不|非"#
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return [] }
        let ns = s as NSString
        var cats: Set<String> = []
        for match in regex.matches(in: s, range: NSRange(location: 0, length: ns.length)) {
            let tok = ns.substring(with: match.range)
            switch tok {
            case "不要", "千万别", "别", "勿", "切勿", "请勿":
                cats.insert("prohibit")
            case "没有", "没", "未", "尚未", "从未", "无":
                cats.insert("absent")
            case "不能", "不可", "不可以", "无法", "禁止":
                cats.insert("forbid")
            default:
                cats.insert("negate")
            }
        }
        return cats
    }

    // MARK: - Normalized number set extraction

    private static func extractNormalizedNumberSet(_ text: String) -> Set<String> {
        var s = text
        // Strip line-start list numbers like "1. " / "2、" / "3) ".
        s = replacingRegex(#"(?m)^\s*\d{1,2}\s*[.、)）]\s+"#, in: s, with: " ")
        // Strip Chinese ordinals 第一..第十.
        s = replacingRegex(#"第[一二三四五六七八九十]"#, in: s, with: " ")
        // Strip non-quantity "一" idioms / vague classifiers when not preceded by another numeral.
        s = replacingRegex(
            #"(?<![0-9零〇一二两三四五六七八九十百千万亿])一(?:不小心|方面|会儿|会|下|些|般|直|起|样|边|种|位|处|版|次|点儿|共|定|致|旦|切|遍|下子)"#,
            in: s,
            with: " "
        )
        s = replacingRegex(
            #"(?<![0-9零〇一二两三四五六七八九十百千万亿])一个(?![月年天小时分钟秒块元万亿])"#,
            in: s,
            with: " "
        )
        // Strip "一" in "另一方面" and common non-numeric numeral idioms ("千万不要", "万一", "十分", etc.).
        s = replacingRegex(
            #"另一方面|千方百计|千万|万一|万分|十分|十足|百忙|一再|再三|一时|一度|一律|一概|一向|一贯|一味|一举|一目|一齐|一并|一早|一连|一通|一番|一阵"#,
            in: s,
            with: " "
        )
        // Strip comparative "一点" (e.g., 好一点/快一点) while preserving "一点开会".
        s = replacingRegex(#"[好快慢多少小大早晚轻重长短高低远近近]一点"#, in: s, with: " ")
        // Normalize HH:00 -> HH, HH:30 -> "HH 半".
        s = replacingRegex(#"\b(\d{1,2}):00\b"#, in: s, with: "$1 ")
        s = replacingRegex(#"\b(\d{1,2}):30\b"#, in: s, with: "$1 半 ")
        // Normalize "百分之X" -> "X%" (handled below via percent token).
        s = replacingRegex(#"百分之([0-9]+(?:\.[0-9]+)?|[零〇一二两三四五六七八九十百千万]+(?:点[零〇一二三四五六七八九]+)?)"#, in: s, with: "$1%")
        // Normalize "点半" -> " 半 " so the integer hour and half-hour are extracted separately.
        s = replacingRegex(#"([0-9零〇一二两三四五六七八九十]+)点半"#, in: s, with: "$1 半 ")
        // Convert Chinese multi-dot version or decimal phrases like "零点六点二" or "三点一四".
        s = replaceMatches(of: #"[零〇一二两三四五六七八九十百千万]+(?:点[零〇一二两三四五六七八九]+)+"#, in: s) { raw in
            let parts = raw.split(separator: "点", omittingEmptySubsequences: false).map(String.init)
            var converted: [String] = []
            for (idx, part) in parts.enumerated() {
                if idx == 0 {
                    if let val = parseRelaxedChineseInt(part) {
                        converted.append(String(val))
                    } else {
                        return raw
                    }
                } else {
                    if let digits = parseChineseDigitRun(part) {
                        converted.append(digits)
                    } else {
                        return raw
                    }
                }
            }
            return converted.joined(separator: ".")
        }

        var result: Set<String> = []
        let tokenPattern = #"(?<![A-Za-z0-9])(-?\d+(?:\.\d+){2,})|(-?\d+(?:\.\d+)?)\s*([十百千万亿]?)(%?)|(?:一半|半个|半天|半小时|半年|半月|半分钟|(?<![一-龥])半)|([零〇一二两三四五六七八九十百千万亿]+)(%?)"#
        guard let regex = try? NSRegularExpression(pattern: tokenPattern) else { return result }
        let ns = s as NSString
        for match in regex.matches(in: s, range: NSRange(location: 0, length: ns.length)) {
            if match.range(at: 1).location != NSNotFound {
                let ver = ns.substring(with: match.range(at: 1))
                result.insert(ver)
            } else if match.range(at: 2).location != NSNotFound {
                let numStr = ns.substring(with: match.range(at: 2))
                let unit = match.range(at: 3).location != NSNotFound ? ns.substring(with: match.range(at: 3)) : ""
                let pct = match.range(at: 4).location != NSNotFound ? ns.substring(with: match.range(at: 4)) : ""
                if let base = Double(numStr) {
                    let mult = unitMultiplier(unit)
                    result.insert(formatCanonicalNumber(base * mult) + pct)
                }
            } else if match.range(at: 5).location != NSNotFound {
                let zh = ns.substring(with: match.range(at: 5))
                let pct = match.range(at: 6).location != NSNotFound ? ns.substring(with: match.range(at: 6)) : ""
                if let val = parseRelaxedChineseInt(zh) {
                    result.insert(String(val) + pct)
                }
            } else {
                result.insert("0.5")
            }
        }
        return result
    }

    private static func unitMultiplier(_ unit: String) -> Double {
        switch unit {
        case "十": return 10
        case "百": return 100
        case "千": return 1_000
        case "万": return 10_000
        case "亿": return 100_000_000
        default: return 1
        }
    }

    private static func formatCanonicalNumber(_ value: Double) -> String {
        if value.rounded() == value && abs(value) < 1e15 {
            if value == 0 { return "0" }
            return String(Int64(value))
        }
        var s = String(format: "%.6f", value)
        while s.contains(".") && (s.hasSuffix("0") || s.hasSuffix(".")) {
            s.removeLast()
        }
        return s == "-0" ? "0" : s
    }

    private static func chineseDigit(_ ch: Character) -> Int64? {
        switch ch {
        case "零", "〇": return 0
        case "一": return 1
        case "二", "两": return 2
        case "三": return 3
        case "四": return 4
        case "五": return 5
        case "六": return 6
        case "七": return 7
        case "八": return 8
        case "九": return 9
        default: return nil
        }
    }

    private static func parseChineseDigitRun(_ s: String) -> String? {
        guard !s.isEmpty else { return nil }
        var out = ""
        for ch in s {
            guard let d = chineseDigit(ch) else { return nil }
            out.append(String(d))
        }
        return out
    }

    private static func parseRelaxedChineseInt(_ s: String) -> Int64? {
        guard !s.isEmpty else { return nil }
        // Ignore bare "十万" style unit-only unless leading 十.
        var total: Int64 = 0
        var section: Int64 = 0
        var number: Int64 = 0
        var hasDigit = false
        var hasUnit = false
        for ch in s {
            if let d = chineseDigit(ch) {
                if hasDigit && !hasUnit {
                    // Digit-by-digit reading like "八四一二"
                    if let run = parseChineseDigitRun(s), let v = Int64(run) {
                        return v
                    }
                    return nil
                }
                number = d
                hasDigit = true
            } else {
                switch ch {
                case "十":
                    section += (hasDigit ? number : 1) * 10
                    number = 0; hasDigit = false; hasUnit = true
                case "百":
                    section += (hasDigit ? number : 1) * 100
                    number = 0; hasDigit = false; hasUnit = true
                case "千":
                    section += (hasDigit ? number : 1) * 1_000
                    number = 0; hasDigit = false; hasUnit = true
                case "万":
                    section += hasDigit ? number : (section == 0 ? 1 : 0)
                    total += section * 10_000
                    section = 0; number = 0; hasDigit = false; hasUnit = true
                case "亿":
                    section += hasDigit ? number : (section == 0 && total == 0 ? 1 : 0)
                    total = (total + section) * 100_000_000
                    section = 0; number = 0; hasDigit = false; hasUnit = true
                default:
                    return nil
                }
            }
        }
        if hasDigit { section += number }
        // Guard against standalone "万"/"亿"/"千"/"百" without any digit (e.g. "千万不要" already stripped, "一万二" -> 10002? keep simple).
        let value = total + section
        if value == 0 && !s.contains("零") && !s.contains("〇") { return nil }
        return value
    }

    private static func replacingRegex(_ pattern: String, in text: String, with template: String) -> String {
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return text }
        let range = NSRange(location: 0, length: (text as NSString).length)
        return regex.stringByReplacingMatches(in: text, range: range, withTemplate: template)
    }

    private static func replaceMatches(of pattern: String, in text: String, transform: (String) -> String) -> String {
        guard let regex = try? NSRegularExpression(pattern: pattern) else { return text }
        let ns = text as NSString
        let matches = regex.matches(in: text, range: NSRange(location: 0, length: ns.length))
        guard !matches.isEmpty else { return text }
        var out = text
        for m in matches.reversed() {
            guard let r = Range(m.range, in: out) else { continue }
            let raw = String(out[r])
            out.replaceSubrange(r, with: transform(raw))
        }
        return out
    }
}
