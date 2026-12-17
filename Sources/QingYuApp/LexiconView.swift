import SwiftUI
import AppKit
import UniformTypeIdentifiers
import QingYuCore

struct LexiconView: View {
    @ObservedObject var viewModel: AppViewModel
    @State private var searchText = ""
    @State private var selectedCategory: LexiconCategory? = nil
    @State private var showConflictsOnly = false
    @State private var selectedEntryID: UUID? = nil
    @State private var editingEntry: LexiconEntry? = nil
    @State private var isAddingNew = false
    @State private var isImporting = false
    @FocusState private var searchFocused: Bool
    @FocusState private var listFocused: Bool

    private var allConflicts: [LexiconConflict] {
        viewModel.store.allConflicts().filter { $0.severity >= .warning }
    }

    private var conflictIDs: Set<UUID> {
        viewModel.store.conflictEntryIDs()
    }

    private var filteredEntries: [LexiconEntry] {
        let base = viewModel.store.searchEntries(query: searchText, category: selectedCategory)
        if showConflictsOnly {
            let ids = conflictIDs
            return base.filter { ids.contains($0.id) }
        }
        return base
    }

    var body: some View {
        let conflicts = conflictIDs
        VStack(alignment: .leading, spacing: 14) {
            // Header
            HStack(alignment: .center, spacing: 8) {
                VStack(alignment: .leading, spacing: 4) {
                    Text("词库管理")
                        .font(.system(size: 22, weight: .bold))
                        .foregroundStyle(QingYuTheme.ink)
                    Text("管理中文高频词、中英混输术语与别名；高风险别名与人名/数字/否定词默认仅作建议，不静默覆盖。")
                        .font(.system(size: 13))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                }
                Spacer()

                if let undo = viewModel.latestLexiconUndo {
                    Button {
                        viewModel.undoLexiconAction()
                    } label: {
                        Label("撤销", systemImage: "arrow.uturn.backward")
                            .font(.system(size: 12, weight: .semibold))
                            .foregroundStyle(QingYuTheme.accent)
                            .padding(.horizontal, 11)
                            .padding(.vertical, 7)
                            .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentSoft))
                            .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(QingYuTheme.accentBorder, lineWidth: 1))
                    }
                    .buttonStyle(.plain)
                    .keyboardShortcut(searchFocused ? nil : KeyboardShortcut("z", modifiers: [.command]))
                    .help("撤销：\(undo.label) (⌘Z)")
                    .accessibilityLabel("撤销上一步词库操作：\(undo.label)")
                }

                Button {
                    isImporting = true
                } label: {
                    Label("导入（含预览）", systemImage: "square.and.arrow.down")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(QingYuTheme.ink)
                        .padding(.horizontal, 11)
                        .padding(.vertical, 7)
                        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.surface))
                        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
                }
                .buttonStyle(.plain)
                .help("支持粘贴或读取 TXT、TSV、CSV 和清语 JSON，导入前先预览新增、合并与冲突")

                Button {
                    exportJSON()
                } label: {
                    Label("导出 JSON", systemImage: "square.and.arrow.up")
                        .font(.system(size: 12, weight: .medium))
                        .foregroundStyle(QingYuTheme.ink)
                        .padding(.horizontal, 11)
                        .padding(.vertical, 7)
                        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.surface))
                        .overlay(RoundedRectangle(cornerRadius: 8, style: .continuous).strokeBorder(QingYuTheme.border, lineWidth: 1))
                }
                .buttonStyle(.plain)

                Button {
                    isAddingNew = true
                } label: {
                    Label("新建词条", systemImage: "plus")
                        .font(.system(size: 12, weight: .semibold))
                        .foregroundStyle(QingYuTheme.accentButtonFg)
                        .padding(.horizontal, 13)
                        .padding(.vertical, 7)
                        .background(RoundedRectangle(cornerRadius: 8, style: .continuous).fill(QingYuTheme.accentButtonBg))
                }
                .buttonStyle(.plain)
                .keyboardShortcut("n", modifiers: [.command])
                .help("新建词条 (⌘N)")
            }

            // Global conflict banner (when any duplicate/alias collision exists)
            if !allConflicts.isEmpty {
                HStack(spacing: 10) {
                    Image(systemName: "exclamationmark.triangle.fill")
                        .foregroundStyle(QingYuTheme.warning)
                    VStack(alignment: .leading, spacing: 2) {
                        Text("检测到 \(allConflicts.count) 处词条重复或别名冲突")
                            .font(.system(size: 12.5, weight: .semibold))
                            .foregroundStyle(QingYuTheme.ink)
                        Text(allConflicts.prefix(2).map(\.message).joined(separator: "；"))
                            .font(.system(size: 11.5))
                            .foregroundStyle(QingYuTheme.inkSecondary)
                            .lineLimit(2)
                    }
                    Spacer()
                    Button(showConflictsOnly ? "显示全部词条" : "仅看冲突词条") {
                        showConflictsOnly.toggle()
                    }
                    .font(.system(size: 12, weight: .semibold))
                    .foregroundStyle(QingYuTheme.warning)
                    .padding(.horizontal, 10)
                    .padding(.vertical, 5)
                    .background(Capsule().fill(QingYuTheme.surface))
                    .overlay(Capsule().strokeBorder(QingYuTheme.warningBorder, lineWidth: 1))
                    .buttonStyle(.plain)
                }
                .padding(.horizontal, 14)
                .padding(.vertical, 10)
                .background(RoundedRectangle(cornerRadius: 10).fill(QingYuTheme.warningSoft))
                .overlay(RoundedRectangle(cornerRadius: 10).strokeBorder(QingYuTheme.warningBorder, lineWidth: 1))
            }

            // Search & category filter strip
            VStack(alignment: .leading, spacing: 10) {
                HStack(spacing: 8) {
                    Image(systemName: "magnifyingglass")
                        .foregroundStyle(QingYuTheme.inkTertiary)
                    TextField("搜索词条、拼音、首字母（如 qysrf / xqwd）或别名… (⌘F)", text: $searchText)
                        .textFieldStyle(.plain)
                        .font(.system(size: 13))
                        .focused($searchFocused)
                        .onSubmit {
                            selectedEntryID = filteredEntries.first?.id
                            listFocused = true
                        }
                        .accessibilityLabel("搜索词库词条")
                    if !searchText.isEmpty {
                        Button {
                            searchText = ""
                        } label: {
                            Label("清除", systemImage: "xmark.circle.fill")
                                .labelStyle(.iconOnly)
                                .foregroundStyle(QingYuTheme.inkTertiary)
                        }
                        .buttonStyle(.plain)
                        .accessibilityLabel("清除搜索词")
                    }
                }
                .padding(.horizontal, 12)
                .padding(.vertical, 8)
                .background(RoundedRectangle(cornerRadius: 9, style: .continuous).fill(QingYuTheme.surface))
                .overlay(RoundedRectangle(cornerRadius: 9, style: .continuous).strokeBorder(searchFocused ? QingYuTheme.accent : QingYuTheme.border, lineWidth: 1))

                // Hidden shortcut helper for ⌘F
                Button("") { searchFocused = true }
                    .keyboardShortcut("f", modifiers: [.command])
                    .frame(width: 0, height: 0)
                    .opacity(0)
                    .accessibilityHidden(true)

                FlowLayout(spacing: 6, lineSpacing: 6) {
                    categoryChip(nil, title: "全部 (\(viewModel.entries.count))")
                    ForEach(LexiconCategory.allCases) { cat in
                        let cnt = viewModel.entries.filter { $0.category == cat }.count
                        categoryChip(cat, title: "\(cat.title) (\(cnt))")
                    }
                }
            }

            // Entry list
            SectionCard(padding: 0) {
                VStack(spacing: 0) {
                    HStack(spacing: 8) {
                        Text("词条 / 拼音 / 状态").frame(width: 210, alignment: .leading)
                        Text("分类").frame(width: 84, alignment: .leading)
                        Text("别名与备注").frame(maxWidth: .infinity, alignment: .leading)
                        Text("词频").frame(width: 46, alignment: .trailing)
                        Text("操作").frame(width: 256, alignment: .trailing)
                    }
                    .font(.system(size: 11.5, weight: .semibold))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                    .padding(.horizontal, 16)
                    .padding(.vertical, 10)
                    .background(QingYuTheme.surfaceSubtle)

                    Divider().overlay(QingYuTheme.border)

                    if filteredEntries.isEmpty {
                        VStack(spacing: 8) {
                            Text(showConflictsOnly ? "当前没有冲突词条" : "没有匹配的词条")
                                .font(.system(size: 14, weight: .medium))
                                .foregroundStyle(QingYuTheme.inkSecondary)
                            Text("可尝试按拼音首字母搜索，或点击右上角「新建词条」。")
                                .font(.system(size: 12))
                                .foregroundStyle(QingYuTheme.inkTertiary)
                        }
                        .frame(maxWidth: .infinity, maxHeight: .infinity)
                        .padding(40)
                    } else {
                        ScrollViewReader { proxy in
                            ScrollView {
                                LazyVStack(spacing: 0) {
                                    ForEach(filteredEntries) { entry in
                                        lexiconRow(entry, hasConflict: conflicts.contains(entry.id)).id(entry.id)
                                        Divider().overlay(QingYuTheme.border.opacity(0.7))
                                    }
                                }
                            }
                            .focusable()
                            .focused($listFocused)
                            .onChange(of: selectedEntryID) { _, id in
                                if let id { proxy.scrollTo(id) }
                            }
                            .onKeyPress(.downArrow) {
                                moveRowSelection(delta: 1)
                                return .handled
                            }
                            .onKeyPress(.upArrow) {
                                moveRowSelection(delta: -1)
                                return .handled
                            }
                            .onKeyPress(.return) {
                                if listFocused, let id = selectedEntryID, let entry = filteredEntries.first(where: { $0.id == id }) {
                                    editingEntry = entry
                                    return .handled
                                }
                                return .ignored
                            }
                        }
                    }

                    // Subtle keyboard accessibility footer
                    Divider().overlay(QingYuTheme.border)
                    HStack(spacing: 12) {
                        Image(systemName: "keyboard")
                            .font(.system(size: 11))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                        Text("快捷键：⌘F 搜索 · ⌘N 新建 · ⌘Z 撤销 · ↑↓ 选择行 · 回车编辑（所有按钮均支持 Tab 聚焦）")
                            .font(.system(size: 11))
                            .foregroundStyle(QingYuTheme.inkTertiary)
                        Spacer()
                        Text("共显示 \(filteredEntries.count) 条")
                            .font(.system(size: 11, weight: .medium))
                            .monospacedDigit()
                            .foregroundStyle(QingYuTheme.inkSecondary)
                    }
                    .padding(.horizontal, 16)
                    .padding(.vertical, 7)
                    .background(QingYuTheme.surfaceSubtle.opacity(0.6))
                }
            }
            .frame(maxHeight: .infinity)
        }
        .padding(24)
        .onAppear { listFocused = true }
        .sheet(isPresented: $isAddingNew) {
            LexiconEditorSheet(entry: nil, store: viewModel.store) { saved in
                viewModel.saveEntry(saved)
            }
        }
        .sheet(item: $editingEntry) { entry in
            LexiconEditorSheet(entry: entry, store: viewModel.store) { saved in
                viewModel.saveEntry(saved)
            }
        }
        .sheet(isPresented: $isImporting) {
            LexiconImportSheet(store: viewModel.store) { preview, skipConflicts, mergeExisting in
                viewModel.applyImportPreview(preview, skipConflicts: skipConflicts, mergeExisting: mergeExisting)
            }
        }
    }

    private func moveRowSelection(delta: Int) {
        guard !filteredEntries.isEmpty else { return }
        if let id = selectedEntryID, let idx = filteredEntries.firstIndex(where: { $0.id == id }) {
            let next = max(0, min(filteredEntries.count - 1, idx + delta))
            selectedEntryID = filteredEntries[next].id
        } else {
            selectedEntryID = filteredEntries.first?.id
        }
    }

    private func categoryChip(_ cat: LexiconCategory?, title: String) -> some View {
        let active = selectedCategory == cat && !showConflictsOnly
        return Button {
            showConflictsOnly = false
            selectedCategory = cat
        } label: {
            Text(title)
                .font(.system(size: 12, weight: active ? .semibold : .regular))
                .foregroundStyle(active ? QingYuTheme.accent : QingYuTheme.inkSecondary)
                .padding(.horizontal, 10)
                .padding(.vertical, 5)
                .background(Capsule().fill(active ? QingYuTheme.accentSoft : QingYuTheme.surface))
                .overlay(Capsule().strokeBorder(active ? QingYuTheme.accentBorder : QingYuTheme.border, lineWidth: 1))
        }
        .buttonStyle(.plain)
        .accessibilityLabel("筛选分类：\(title)")
    }

    private func lexiconRow(_ entry: LexiconEntry, hasConflict: Bool) -> some View {
        let isSelected = selectedEntryID == entry.id

        return HStack(alignment: .center, spacing: 8) {
            VStack(alignment: .leading, spacing: 3) {
                HStack(spacing: 6) {
                    Text(entry.term)
                        .font(.system(size: 13.5, weight: .semibold))
                        .foregroundStyle(entry.enabled ? QingYuTheme.ink : QingYuTheme.inkTertiary)
                    if entry.pinned {
                        PillTag(text: "置顶", foreground: QingYuTheme.accent, background: QingYuTheme.accentSoft, icon: "pin.fill")
                    }
                    if !entry.enabled {
                        PillTag(text: "已停用", foreground: QingYuTheme.inkTertiary, background: QingYuTheme.surfaceSubtle, icon: "pause.circle")
                    }
                    if hasConflict {
                        PillTag(text: "冲突", foreground: QingYuTheme.warning, background: QingYuTheme.warningSoft, icon: "exclamationmark.triangle")
                    }
                }
                Text("\(entry.pinyin) · 首字母 \(entry.initials)")
                    .font(.system(size: 11))
                    .foregroundStyle(QingYuTheme.inkTertiary)
                    .lineLimit(1)
            }
            .frame(width: 210, alignment: .leading)

            PillTag(text: entry.category.title)
                .frame(width: 84, alignment: .leading)

            VStack(alignment: .leading, spacing: 4) {
                if !entry.aliases.isEmpty {
                    FlowLayout(spacing: 4, lineSpacing: 4) {
                        ForEach(entry.aliases, id: \.self) { alias in
                            let (risk, _) = ChineseFormatter.classifyAliasRisk(alias: alias, entry: entry)
                            HStack(spacing: 3) {
                                if risk == .high {
                                    Image(systemName: "exclamationmark.shield")
                                        .font(.system(size: 9.5))
                                }
                                Text(alias)
                                    .font(.system(size: 11, weight: .medium))
                            }
                            .foregroundStyle(risk == .high ? QingYuTheme.warning : QingYuTheme.inkSecondary)
                            .padding(.horizontal, 6.5)
                            .padding(.vertical, 2)
                            .background(RoundedRectangle(cornerRadius: 5).fill(risk == .high ? QingYuTheme.warningSoft : QingYuTheme.surfaceSubtle))
                            .overlay(RoundedRectangle(cornerRadius: 5).strokeBorder(risk == .high ? QingYuTheme.warningBorder : QingYuTheme.border, lineWidth: 0.8))
                            .help(risk == .high ? "高风险别名：命中时仅作为建议，不静默替换" : "低风险别名：命中时自动替换并可撤销")
                        }
                    }
                }
                if !entry.note.isEmpty {
                    Text(entry.note)
                        .font(.system(size: 11.5))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                        .lineLimit(1)
                }
                if entry.aliases.isEmpty && entry.note.isEmpty {
                    Text("仅参与同音建议与热词提示")
                        .font(.system(size: 11.5))
                        .foregroundStyle(QingYuTheme.inkTertiary)
                }
            }
            .frame(maxWidth: .infinity, alignment: .leading)

            Text("\(entry.frequency)")
                .font(.system(size: 12, weight: .medium, design: .rounded))
                .monospacedDigit()
                .foregroundStyle(QingYuTheme.inkSecondary)
                .frame(width: 46, alignment: .trailing)

            // Clear, labeled, comfortably sized, keyboard-accessible action buttons
            HStack(spacing: 5) {
                rowActionButton(
                    title: entry.pinned ? "取消置顶" : "置顶",
                    shortTitle: "置顶",
                    icon: entry.pinned ? "pin.fill" : "pin",
                    active: entry.pinned,
                    tint: QingYuTheme.accent,
                    softBg: QingYuTheme.accentSoft,
                    accessibility: entry.pinned ? "取消置顶词条「\(entry.term)」" : "置顶词条「\(entry.term)」以提高优先级"
                ) {
                    viewModel.toggleEntryPinned(id: entry.id)
                }

                rowActionButton(
                    title: "编辑",
                    shortTitle: "编辑",
                    icon: "pencil",
                    active: false,
                    tint: QingYuTheme.ink,
                    softBg: QingYuTheme.surfaceSubtle,
                    accessibility: "编辑词条「\(entry.term)」"
                ) {
                    editingEntry = entry
                }

                rowActionButton(
                    title: entry.enabled ? "已启用" : "已停用",
                    shortTitle: entry.enabled ? "启用" : "停用",
                    icon: entry.enabled ? "checkmark.circle.fill" : "pause.circle",
                    active: entry.enabled,
                    tint: entry.enabled ? QingYuTheme.success : QingYuTheme.inkTertiary,
                    softBg: entry.enabled ? QingYuTheme.successSoft : QingYuTheme.surfaceSubtle,
                    accessibility: entry.enabled ? "停用词条「\(entry.term)」" : "启用词条「\(entry.term)」"
                ) {
                    viewModel.toggleEntryEnabled(id: entry.id)
                }

                rowActionButton(
                    title: "删除",
                    shortTitle: "删除",
                    icon: "trash",
                    active: false,
                    tint: QingYuTheme.danger,
                    softBg: QingYuTheme.dangerSoft,
                    accessibility: "删除词条「\(entry.term)」，删除后可按 ⌘Z 撤销"
                ) {
                    viewModel.deleteEntry(id: entry.id)
                }
            }
            .frame(width: 256, alignment: .trailing)
        }
        .padding(.horizontal, 16)
        .padding(.vertical, 10)
        .background(isSelected ? QingYuTheme.accentSoft.opacity(0.45) : Color.clear)
        .contentShape(Rectangle())
        .onTapGesture { listFocused = true; selectedEntryID = entry.id }
        .onTapGesture(count: 2) { editingEntry = entry }
        .opacity(entry.enabled ? 1.0 : 0.72)
    }

    private func rowActionButton(
        title: String,
        shortTitle: String,
        icon: String,
        active: Bool,
        tint: Color,
        softBg: Color,
        accessibility: String,
        action: @escaping () -> Void
    ) -> some View {
        Button(action: action) {
            HStack(spacing: 3) {
                Image(systemName: icon)
                    .font(.system(size: 11, weight: .medium))
                Text(shortTitle)
                    .font(.system(size: 11.5, weight: active ? .semibold : .medium))
            }
            .foregroundStyle(active ? tint : (tint == QingYuTheme.danger ? QingYuTheme.danger : QingYuTheme.inkSecondary))
            .padding(.horizontal, 7)
            .frame(minHeight: 28)
            .background(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .fill(active ? softBg : QingYuTheme.surfaceSubtle.opacity(0.75))
            )
            .overlay(
                RoundedRectangle(cornerRadius: 7, style: .continuous)
                    .strokeBorder(active ? tint.opacity(0.45) : QingYuTheme.border, lineWidth: 1)
            )
        }
        .buttonStyle(.plain)
        .help(title)
        .accessibilityLabel(accessibility)
    }

    private func exportJSON() {
        let panel = NSSavePanel()
        panel.title = "导出清语词库与联想规则"
        panel.nameFieldStringValue = "qingyu-lexicon.json"
        panel.allowedContentTypes = [.json]
        if panel.runModal() == .OK, let url = panel.url {
            do {
                let data = try viewModel.store.exportJSONData()
                try data.write(to: url, options: .atomic)
                viewModel.showBanner("已导出词库到 \(url.lastPathComponent)")
            } catch {
                viewModel.showBanner("导出失败：\(error.localizedDescription)")
            }
        }
    }
}

// MARK: - Editor Sheet with Live Conflict & Duplicate Detection

private struct LexiconEditorSheet: View {
    let entry: LexiconEntry?
    let store: LexiconStore
    let onSave: (LexiconEntry) -> Void
    @Environment(\.dismiss) private var dismiss

    @State private var term: String = ""
    @State private var category: LexiconCategory = .custom
    @State private var aliasesText: String = ""
    @State private var note: String = ""
    @State private var pinned: Bool = false

    private var parsedAliases: [String] {
        aliasesText
            .split(whereSeparator: { $0 == "," || $0 == "，" })
            .map { String($0).trimmingCharacters(in: .whitespaces) }
            .filter { !$0.isEmpty }
    }

    private var draftEntry: LexiconEntry {
        LexiconEntry(
            id: entry?.id ?? UUID(),
            term: term,
            category: category,
            aliases: parsedAliases,
            frequency: entry?.frequency ?? 5,
            lastUsedAt: entry?.lastUsedAt,
            pinned: pinned,
            enabled: entry?.enabled ?? true,
            note: note
        )
    }

    private var conflicts: [LexiconConflict] {
        store.detectConflicts(for: draftEntry, ignoringID: entry?.id)
    }

    private var hasBlockingDuplicate: Bool {
        conflicts.contains { $0.severity == .error }
    }

    var body: some View {
        VStack(alignment: .leading, spacing: 14) {
            Text(entry == nil ? "新建词条" : "编辑词条")
                .font(.system(size: 18, weight: .bold))
                .foregroundStyle(QingYuTheme.ink)

            VStack(alignment: .leading, spacing: 5) {
                Text("标准词条").font(.system(size: 12, weight: .medium)).foregroundStyle(QingYuTheme.inkSecondary)
                TextField("例如：清语输入法 / Qwen3-ASR / 产品评审", text: $term)
                    .textFieldStyle(.roundedBorder)
                if !draftEntry.term.isEmpty {
                    Text("自动拼音：\(draftEntry.pinyin)   首字母：\(draftEntry.initials)")
                        .font(.system(size: 11.5))
                        .foregroundStyle(QingYuTheme.accent)
                }
            }

            HStack {
                VStack(alignment: .leading, spacing: 5) {
                    Text("分类").font(.system(size: 12, weight: .medium)).foregroundStyle(QingYuTheme.inkSecondary)
                    Picker("", selection: $category) {
                        ForEach(LexiconCategory.allCases) { cat in
                            Text(cat.title).tag(cat)
                        }
                    }
                    .labelsHidden()
                    .frame(width: 150)
                }
                Spacer()
                Toggle("置顶（提高热词与同音排序优先级）", isOn: $pinned)
                    .toggleStyle(.checkbox)
                    .padding(.top, 16)
            }

            VStack(alignment: .leading, spacing: 5) {
                Text("误识别别名（用逗号分隔；拼写差异大或含数字/否定词时默认仅作建议）")
                    .font(.system(size: 12, weight: .medium))
                    .foregroundStyle(QingYuTheme.inkSecondary)
                TextField("例如：Git Hub, git hub, github", text: $aliasesText)
                    .textFieldStyle(.roundedBorder)
            }

            VStack(alignment: .leading, spacing: 5) {
                Text("备注（可选）").font(.system(size: 12, weight: .medium)).foregroundStyle(QingYuTheme.inkSecondary)
                TextField("例如：常与某个同音词混淆", text: $note)
                    .textFieldStyle(.roundedBorder)
            }

            if !conflicts.isEmpty {
                VStack(alignment: .leading, spacing: 6) {
                    ForEach(conflicts) { c in
                        HStack(alignment: .top, spacing: 6) {
                            Image(systemName: c.severity.symbolName)
                                .font(.system(size: 12))
                                .foregroundStyle(color(for: c.severity))
                                .padding(.top, 1)
                            Text("[\(c.severity.label)] \(c.message)")
                                .font(.system(size: 11.5))
                                .foregroundStyle(QingYuTheme.ink)
                                .fixedSize(horizontal: false, vertical: true)
                        }
                    }
                }
                .padding(10)
                .frame(maxWidth: .infinity, alignment: .leading)
                .background(RoundedRectangle(cornerRadius: 8).fill(hasBlockingDuplicate ? QingYuTheme.dangerSoft : QingYuTheme.warningSoft))
                .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(hasBlockingDuplicate ? QingYuTheme.dangerBorder : QingYuTheme.warningBorder, lineWidth: 1))
            }

            Spacer()

            HStack {
                if hasBlockingDuplicate {
                    Text("请修改词条名，或点击「合并到已有词条」")
                        .font(.system(size: 11.5))
                        .foregroundStyle(QingYuTheme.danger)
                }
                Spacer()
                Button("取消") { dismiss() }
                Button(hasBlockingDuplicate ? "合并到已有词条" : "保存") {
                    onSave(draftEntry)
                    dismiss()
                }
                .buttonStyle(.borderedProminent)
                .disabled(draftEntry.term.isEmpty)
            }
        }
        .padding(22)
        .frame(minWidth: 490, maxWidth: 490, minHeight: 380)
        .onAppear {
            if let entry {
                term = entry.term
                category = entry.category
                aliasesText = entry.aliases.joined(separator: ", ")
                note = entry.note
                pinned = entry.pinned
            }
        }
    }

    private func color(for severity: ConflictSeverity) -> Color {
        switch severity {
        case .error: return QingYuTheme.danger
        case .warning: return QingYuTheme.warning
        case .info: return QingYuTheme.accent
        }
    }
}

// MARK: - Import Sheet with Live Preview & Conflict Handling

struct LexiconImportSheet: View {
    let store: LexiconStore
    let onApply: (ImportPreviewResult, Bool, Bool) -> Void
    @Environment(\.dismiss) private var dismiss

    @State private var rawText = ""
    @State private var fileExtension: String?
    @State private var readError: String?
    @State private var category: LexiconCategory = .custom
    @State private var skipConflicts = true
    @State private var mergeExisting = true

    var body: some View {
        let preview = store.previewImport(rawText, defaultCategory: category, fileExtension: fileExtension)
        let effectiveImportCount = preview.addCount + (mergeExisting ? preview.mergeCount : 0)
            + (skipConflicts ? 0 : preview.conflictCount)
        VStack(alignment: .leading, spacing: 12) {
            HStack {
                VStack(alignment: .leading, spacing: 2) {
                    Text("批量导入词库（带预览）")
                        .font(.system(size: 18, weight: .bold))
                    Text("支持纯词、误识别 -> 标准词、TSV、CSV 和清语 JSON（只导入词条，不导入联想）。")
                        .font(.system(size: 12))
                        .foregroundStyle(QingYuTheme.inkSecondary)
                }
                Spacer()
                Button("从文件读取…") { loadFromFile() }
                    .buttonStyle(.bordered)
                    .controlSize(.small)
            }

            HStack(spacing: 14) {
                HStack(spacing: 6) {
                    Text("默认分类：").font(.system(size: 12))
                    Picker("", selection: $category) {
                        ForEach(LexiconCategory.allCases) { cat in
                            Text(cat.title).tag(cat)
                        }
                    }
                    .labelsHidden()
                    .frame(width: 120)
                }
                Toggle("跳过冲突行", isOn: $skipConflicts).font(.system(size: 12))
                Toggle("已有词条合并新增别名", isOn: $mergeExisting).font(.system(size: 12))
                Spacer()
            }

            HStack(spacing: 12) {
                VStack(alignment: .leading, spacing: 6) {
                    Text("输入内容").font(.system(size: 12, weight: .semibold)).foregroundStyle(QingYuTheme.inkSecondary)
                    if let readError { Text(readError).foregroundStyle(QingYuTheme.danger) }
                    TextEditor(text: $rawText)
                        .font(.system(size: 12, design: .monospaced))
                        .padding(6)
                        .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.border, lineWidth: 1))
                }
                .frame(width: 270)

                VStack(alignment: .leading, spacing: 6) {
                    HStack(spacing: 6) {
                        Text("导入预览").font(.system(size: 12, weight: .semibold)).foregroundStyle(QingYuTheme.inkSecondary)
                        Spacer()
                        PillTag(text: "新增 \(preview.addCount)", foreground: QingYuTheme.success, background: QingYuTheme.successSoft)
                        PillTag(text: "合并 \(preview.mergeCount)", foreground: QingYuTheme.accent, background: QingYuTheme.accentSoft)
                        PillTag(text: "跳过 \(preview.duplicateCount)", foreground: QingYuTheme.inkSecondary, background: QingYuTheme.surfaceSubtle)
                        if preview.conflictCount + preview.invalidCount > 0 {
                            PillTag(text: "异常 \(preview.conflictCount + preview.invalidCount)", foreground: QingYuTheme.warning, background: QingYuTheme.warningSoft)
                        }
                    }

                    ScrollView {
                        LazyVStack(spacing: 4) {
                            ForEach(preview.rows) { row in
                                HStack(alignment: .top, spacing: 8) {
                                    Text("L\(row.lineNumber)")
                                        .font(.system(size: 10.5, design: .monospaced))
                                        .foregroundStyle(QingYuTheme.inkTertiary)
                                        .frame(width: 26, alignment: .leading)
                                    PillTag(
                                        text: row.status.label,
                                        foreground: statusColor(row.status),
                                        background: statusColor(row.status).opacity(0.14),
                                        icon: row.status.symbolName
                                    )
                                    VStack(alignment: .leading, spacing: 1) {
                                        Text(row.term.isEmpty ? row.rawLine : row.term)
                                            .font(.system(size: 12, weight: .semibold))
                                            .foregroundStyle(QingYuTheme.ink)
                                        Text(row.detail)
                                            .font(.system(size: 11))
                                            .foregroundStyle(QingYuTheme.inkSecondary)
                                    }
                                    Spacer()
                                }
                                .padding(7)
                                .background(RoundedRectangle(cornerRadius: 7).fill(QingYuTheme.surfaceSubtle.opacity(0.65)))
                            }
                        }
                    }
                    .padding(6)
                    .overlay(RoundedRectangle(cornerRadius: 8).strokeBorder(QingYuTheme.border, lineWidth: 1))
                }
                .frame(maxWidth: .infinity)
            }

            HStack {
                Spacer()
                Button("取消") { dismiss() }
                Button("确认导入 \(effectiveImportCount) 项") {
                    onApply(preview, skipConflicts, mergeExisting)
                    dismiss()
                }
                .buttonStyle(.borderedProminent)
                .disabled(effectiveImportCount == 0)
            }
        }
        .padding(20)
        .frame(width: 740, height: 460)
    }

    private func statusColor(_ status: ImportRowStatus) -> Color {
        switch status {
        case .add: return QingYuTheme.success
        case .merge: return QingYuTheme.accent
        case .duplicate: return QingYuTheme.inkTertiary
        case .conflict: return QingYuTheme.warning
        case .invalid: return QingYuTheme.danger
        }
    }

    private func loadFromFile() {
        let panel = NSOpenPanel()
        panel.allowedContentTypes = [.plainText, .tabSeparatedText, .commaSeparatedText, .json]
        panel.allowsMultipleSelection = false
        if panel.runModal() == .OK, let url = panel.url {
            do {
                rawText = try String(contentsOf: url, encoding: .utf8)
                fileExtension = url.pathExtension
                readError = nil
            } catch {
                rawText = ""
                fileExtension = nil
                readError = "无法读取文件，请检查 UTF-8 编码"
            }
        }
    }
}
