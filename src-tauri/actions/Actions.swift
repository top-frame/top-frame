// Top Frame's actions in the Shortcuts app. macOS starts this small extension when a shortcut runs one of them, and keeps it
// asleep for the next one. A timer that ended it here made the next action fail, so that is left to macOS.
// Each one asks the running app (Connection.swift) the same way as the command line, so `topframe help` explains them all.
import AppIntents
import Foundation

/// An icon is named in a word: an app, or one of macOS's own such as wifi. One line, because it is part of a command.
func name(_ text: String) throws -> String {
    let name = text.trimmingCharacters(in: .whitespacesAndNewlines)
    guard !name.isEmpty, !name.contains(where: \.isNewline) else { throw Problem(text: "Name an icon, such as Tailscale or wifi") }
    return name
}

enum Section: String, AppEnum {
    case visible, hidden, alwaysHidden = "always-hidden"
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Section"
    static let caseDisplayRepresentations: [Section: DisplayRepresentation] = [
        .visible: "Visible", .hidden: "Hidden", .alwaysHidden: "Always Hidden",
    ]
}

enum Side: String, AppEnum {
    case before, after
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Side"
    static let caseDisplayRepresentations: [Side: DisplayRepresentation] = [.before: "before", .after: "after"]
}

enum Trigger: String, AppEnum {
    case hover, click
    static let typeDisplayRepresentation: TypeDisplayRepresentation = "Trigger"
    static let caseDisplayRepresentations: [Trigger: DisplayRepresentation] = [
        .hover: "hovering the menu bar", .click: "a click on empty menu bar space",
    ]
}

struct ShowIcons: AppIntent {
    static let title: LocalizedStringResource = "Show Hidden Icons"
    static let description = IntentDescription("Brings the hidden menu bar icons back.")
    @Parameter(title: "Always Hidden Too", default: false) var all: Bool
    func perform() async throws -> some IntentResult {
        try topframe(all ? "reveal-all" : "reveal")
        return .result()
    }
}

struct HideIcons: AppIntent {
    static let title: LocalizedStringResource = "Hide Icons"
    static let description = IntentDescription("Hides the menu bar icons you picked.")
    func perform() async throws -> some IntentResult {
        try topframe("hide")
        return .result()
    }
}

struct AreIconsShown: AppIntent {
    static let title: LocalizedStringResource = "Are Icons Shown"
    static let description = IntentDescription("Whether the hidden icons are back on the menu bar right now.")
    func perform() async throws -> some IntentResult & ReturnsValue<Bool> {
        let state = try JSONSerialization.jsonObject(with: Data(try topframe("status").utf8)) as? [String: Any]
        return .result(value: state?["hide"] as? String != "hidden")
    }
}

struct ShowOneIcon: AppIntent {
    static let title: LocalizedStringResource = "Show One Icon"
    static let description = IntentDescription("Brings one hidden icon back for a few seconds.")
    @Parameter(title: "Icon") var icon: String
    func perform() async throws -> some IntentResult {
        try topframe("show-icon", name(icon))
        return .result()
    }
}

struct OpenIcon: AppIntent {
    static let title: LocalizedStringResource = "Open Icon"
    static let description = IntentDescription("Opens an icon's menu, hidden or not. Needs Accessibility for Top Frame.")
    @Parameter(title: "Icon") var icon: String
    func perform() async throws -> some IntentResult {
        try topframe("open-icon", name(icon))
        return .result()
    }
}

struct MoveIcon: AppIntent {
    static let title: LocalizedStringResource = "Move Icon to Section"
    static let description = IntentDescription("Puts an app's icon into Visible, Hidden or Always Hidden.")
    @Parameter(title: "App") var icon: String
    @Parameter(title: "Section") var section: Section
    static var parameterSummary: some ParameterSummary { Summary("Move \(\.$icon) to \(\.$section)") }
    func perform() async throws -> some IntentResult {
        try topframe("move", name(icon) + " " + section.rawValue)
        return .result()
    }
}

struct OrderIcon: AppIntent {
    static let title: LocalizedStringResource = "Move Icon Next to Another"
    static let description = IntentDescription("Puts an icon right before or after another one. The pointer is busy for a second. Needs Accessibility for Top Frame.")
    @Parameter(title: "Icon") var icon: String
    @Parameter(title: "Side", default: .after) var side: Side
    @Parameter(title: "Other Icon") var other: String
    static var parameterSummary: some ParameterSummary { Summary("Move \(\.$icon) \(\.$side) \(\.$other)") }
    func perform() async throws -> some IntentResult {
        try topframe("move", "\(name(icon)) \(side.rawValue) \(name(other))")
        return .result()
    }
}

struct GetLayout: AppIntent {
    static let title: LocalizedStringResource = "Get Menu Bar Layout"
    static let description = IntentDescription("Which apps are in Visible, Hidden and Always Hidden, as JSON text.")
    func perform() async throws -> some IntentResult & ReturnsValue<String> {
        .result(value: try topframe("layout", "get"))
    }
}

struct SetLayout: AppIntent {
    static let title: LocalizedStringResource = "Set Menu Bar Layout"
    static let description = IntentDescription("Puts every app where the text from Get Menu Bar Layout says.")
    @Parameter(title: "Layout", inputOptions: String.IntentInputOptions(multiline: true)) var layout: String
    func perform() async throws -> some IntentResult {
        // Only the text itself: the command line also takes a file's path here.
        let text = layout.trimmingCharacters(in: .whitespacesAndNewlines)
        guard text.hasPrefix("{") else { throw Problem(text: "The layout is the text from Get Menu Bar Layout") }
        try topframe("layout", "set " + text)
        return .result()
    }
}

struct AddSeparator: AppIntent {
    static let title: LocalizedStringResource = "Add Separator"
    static let description = IntentDescription("Adds a separator at the end of Top Frame's items, or right after one of them, such as cpu.")
    @Parameter(title: "After") var item: String?
    func perform() async throws -> some IntentResult {
        try topframe("add-separator", item.map { "after " + (try name($0)) } ?? "")
        return .result()
    }
}

struct RemoveSeparator: AppIntent {
    static let title: LocalizedStringResource = "Remove Separator"
    static let description = IntentDescription("Removes the last separator, or the one right after one of Top Frame's items, such as cpu.")
    @Parameter(title: "After") var item: String?
    func perform() async throws -> some IntentResult {
        try topframe("remove-separator", item.map { "after " + (try name($0)) } ?? "")
        return .result()
    }
}

struct SearchIcons: AppIntent {
    static let title: LocalizedStringResource = "Search the Menu Bar"
    static let description = IntentDescription("Opens the finder with this text typed in.")
    @Parameter(title: "Text") var text: String?
    func perform() async throws -> some IntentResult {
        try topframe("search", text ?? "")
        return .result()
    }
}

struct RevealOn: AppIntent {
    static let title: LocalizedStringResource = "Change What Reveals Icons"
    static let description = IntentDescription("Whether hovering the menu bar, or a click on its empty space, brings hidden icons back.")
    @Parameter(title: "Trigger") var trigger: Trigger
    @Parameter(title: "On", default: true) var on: Bool
    static var parameterSummary: some ParameterSummary { Summary("Reveal icons on \(\.$trigger): \(\.$on)") }
    func perform() async throws -> some IntentResult {
        try topframe("reveal-on", trigger.rawValue + (on ? " on" : " off"))
        return .result()
    }
}

@main
struct TopFrameActions: AppIntentsExtension {}
