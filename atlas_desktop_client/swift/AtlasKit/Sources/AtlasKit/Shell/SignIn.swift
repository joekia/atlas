import SwiftUI

/// What stands under the app's name before anybody is signed in.
struct Hello<Inside: View>: View {
    let app: AppModel
    @ViewBuilder let inside: Inside
    @Environment(\.palette) private var palette
    @Environment(\.window) private var window
    @Environment(\.edges) private var edges

    var body: some View {
        ScrollView {
            VStack(alignment: .leading, spacing: 24) {
                Text(false.orTouch ? "// Music player" : "// Desktop client").label().foregroundStyle(palette.inkFaint)
                Text("ATLAS").font(Face.display.font(96)).frame(height: 88)
                VStack(alignment: .leading, spacing: 12) { inside }
                    .padding(16)
                    .frame(maxWidth: 760, alignment: .leading)
                    .overlay { Rectangle().strokeBorder(palette.line) }
            }
            .frame(maxWidth: .infinity, alignment: .leading)
            .padding(EdgeInsets(top: app.buttonsTake > 0 ? clamp(64, 0.091 * window.height, 90) + 16 : max(48, edges.top + 24), leading: window.isSmall ? 16 : 32, bottom: 32, trailing: window.isSmall ? 16 : 32))
        }
        #if os(macOS)
        // Without the row the window is moved by a strip at its top, as high as a title bar.
        .overlay(alignment: .top) { Color.clear.frame(height: 28).contentShape(.rect).gesture(TapGesture(count: 2).onEnded { WindowRow.pressedTwice(NSApp.currentEvent?.window) }).gesture(WindowDragGesture()) }
        #endif
    }
}

struct Starting: View {
    let words: String
    @Environment(\.palette) private var palette
    var body: some View {
        Text("Starting").label().foregroundStyle(palette.inkFaint)
        Text(words)
    }
}

/// The sign-in to Navidrome. What is typed goes to the engine, and from there to the keychain and nowhere else.
struct SignIn: View {
    let app: AppModel
    let session: Session
    @State private var address = ""
    @State private var user = ""
    @State private var password = ""
    @State private var isShown = false
    @State private var asking = false
    @State private var said: (words: String, wrong: Bool) = ("", false)
    @FocusState private var onPassword: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        Text("Sign in to Navidrome").label().foregroundStyle(palette.inkFaint)
        VStack(alignment: .leading, spacing: 8) {
            Text("Address").label().foregroundStyle(palette.inkFaint)
            Field(text: $address, hint: "music.example.ts.net")
                #if os(iOS)
                .keyboardType(.URL)
                #endif
            Text("User name").label().foregroundStyle(palette.inkFaint)
            Field(text: $user).textContentType(.username)
            Text("Password").label().foregroundStyle(palette.inkFaint)
            HStack(spacing: 8) {
                Field(text: $password, isSecret: !isShown).textContentType(.password).focused($onPassword)
                BracketKey(words: isShown ? "Hide" : "Show") { isShown.toggle() }
            }
            HStack(spacing: 8) {
                BracketKey(words: "Sign in", can: !asking, press: go)
                if session.can_retry == true { BracketKey(words: "Try again") { Task { await app.checkSession() } } }
            }
            .padding(.top, 8)
        }
        .frame(maxWidth: 420, alignment: .leading)
        .onSubmit(go)
        if !said.words.isEmpty { Text(said.words).foregroundStyle(said.wrong ? palette.signal : palette.ink) }
        Text("The password is kept in this computer's keychain and nowhere else. The address and the user name are kept with the app's settings.".here).small().foregroundStyle(palette.inkMuted)
            .onAppear {
                address = (session.address ?? "").replacing(/^https:\/\//, with: "")
                user = session.user ?? ""
                if let why = session.why { said = (why, true) }
            }
    }

    private func go() {
        guard !asking else { return }
        asking = true
        #if os(iOS)
        // The answer stands where the keyboard is.
        UIApplication.shared.sendAction(#selector(UIResponder.resignFirstResponder), to: nil, from: nil, for: nil)
        #endif
        said = ("Asking Navidrome.", false)
        Task {
            if let why = await app.signIn(address: address, user: user, password: password) {
                said = (why, true)
                #if os(macOS)
                onPassword = true
                #endif
            } else { password = "" }
            asking = false
        }
    }
}

/// A line to type in: square, ruled, mono.
struct Field: View {
    @Binding var text: String
    var hint = ""
    var isSecret = false
    @FocusState private var focused: Bool
    @Environment(\.palette) private var palette

    var body: some View {
        Group {
            if isSecret { SecureField("", text: $text) } else { TextField("", text: $text, prompt: Text(hint).foregroundStyle(palette.inkFaint)) }
        }
        .textFieldStyle(.plain)
        .autocorrectionDisabled()
        #if os(iOS)
        .textInputAutocapitalization(.never)
        #endif
        .font(Face.mono.font(false.orTouch ? 15 : 12))
        .foregroundStyle(palette.ink)
        .focused($focused)
        .padding(.horizontal, 13)
        .frame(height: false.orTouch ? 44 : 34)
        .background(palette.surface1)
        .overlay { Rectangle().strokeBorder(palette.lineStrong) }
        .overlay { if focused { Rectangle().inset(by: -2.5).stroke(palette.ink) } }
    }
}
