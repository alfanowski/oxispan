import AuthenticationServices
import Ferrux
import UIKit

/// Registers Sign in with Apple and its button.
@MainActor
public enum AskSignIn: Module {
    public static func register(in registry: Registry) {
        registry.register { request in
            guard case let .signIn(nonce) = request else { return nil }
            return { session, controller in
                let apple = ASAuthorizationAppleIDProvider().createRequest()
                apple.requestedScopes = [.fullName, .email]
                apple.nonce = nonce
                let coordinator = SignInCoordinator(session: session, window: controller.view.window)
                let authorization = ASAuthorizationController(authorizationRequests: [apple])
                authorization.delegate = coordinator
                authorization.presentationContextProvider = coordinator
                authorization.performRequests()
            }
        }
        registry.register(control: { request, run in
            guard case .signIn = request else { return nil }
            return AppleSignInControl(run: run)
        })
    }
}

@MainActor
private final class AppleSignInControl: UIControl {
    private let run: @MainActor () -> Void
    private var button: ASAuthorizationAppleIDButton?
    private var dark = false

    init(run: @escaping @MainActor () -> Void) {
        self.run = run
        super.init(frame: .zero)
        isAccessibilityElement = true
        accessibilityTraits = .button
        registerForTraitChanges([UITraitUserInterfaceStyle.self]) { (self: Self, _) in
            self.rebuild()
        }
        rebuild()
    }

    @available(*, unavailable)
    required init?(coder _: NSCoder) { fatalError() }

    override func didMoveToWindow() {
        super.didMoveToWindow()
        rebuild()
    }

    private func rebuild() {
        let dark = traitCollection.userInterfaceStyle == .dark
        guard button == nil || dark != self.dark else { return }
        self.dark = dark
        button?.removeFromSuperview()
        let button = ASAuthorizationAppleIDButton(type: .signIn, style: dark ? .white : .black)
        button.isAccessibilityElement = false
        button.translatesAutoresizingMaskIntoConstraints = false
        button.addAction(UIAction { [weak self] _ in self?.run() }, for: .touchUpInside)
        addSubview(button)
        NSLayoutConstraint.activate([
            button.leadingAnchor.constraint(equalTo: leadingAnchor),
            button.trailingAnchor.constraint(equalTo: trailingAnchor),
            button.topAnchor.constraint(equalTo: topAnchor),
            button.bottomAnchor.constraint(equalTo: bottomAnchor),
        ])
        self.button = button
        invalidateIntrinsicContentSize()
    }

    override var intrinsicContentSize: CGSize {
        button?.intrinsicContentSize ?? .zero
    }

    override func accessibilityActivate() -> Bool {
        run()
        return true
    }
}

@MainActor
private final class SignInCoordinator: AskCoordinator, ASAuthorizationControllerDelegate, ASAuthorizationControllerPresentationContextProviding {
    private weak var window: UIWindow?

    init(session: AskSession, window: UIWindow?) {
        self.window = window
        super.init(session: session)
    }

    func presentationAnchor(for _: ASAuthorizationController) -> ASPresentationAnchor {
        if let window { return window }
        if let sceneWindow = UIApplication.shared.connectedScenes
            .compactMap({ ($0 as? UIWindowScene)?.keyWindow })
            .first
        {
            return sceneWindow
        }
        return UIWindow()
    }

    func authorizationController(
        controller _: ASAuthorizationController,
        didCompleteWithAuthorization authorization: ASAuthorization
    ) {
        guard let credential = authorization.credential as? ASAuthorizationAppleIDCredential else {
            session.send(.refused(.failed))
            return
        }
        let formatted = credential.fullName
            .map { PersonNameComponentsFormatter().string(from: $0) }?
            .trimmingCharacters(in: .whitespacesAndNewlines) ?? ""
        let name = formatted.isEmpty ? nil : formatted
        let token = credential.identityToken.flatMap { String(data: $0, encoding: .utf8) }
        let code = credential.authorizationCode.flatMap { String(data: $0, encoding: .utf8) }
        session.send(.credential(AskCredential(
            identifier: credential.user,
            name: name,
            email: credential.email,
            token: token,
            code: code
        )))
    }

    func authorizationController(
        controller _: ASAuthorizationController,
        didCompleteWithError error: any Error
    ) {
        if let error = error as? ASAuthorizationError, error.code == .canceled {
            session.send(.cancelled)
        } else {
            session.send(.refused(.failed))
        }
    }
}
