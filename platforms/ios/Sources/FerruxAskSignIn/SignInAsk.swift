import AuthenticationServices
import Ferrux
import UIKit

/// Registers Sign in with Apple and its button.
@MainActor
public enum AskSignIn: Module {
    public static func register(in registry: Registry) {
        registry.register(SignInPresenter())
    }
}

@MainActor
private final class SignInPresenter: AskPresenting {
    func screen(for request: AskRequest) -> AskScreen? {
        guard case let .signIn(nonce) = request else { return nil }
        return { session, controller in
            let apple = ASAuthorizationAppleIDProvider().createRequest()
            apple.requestedScopes = [.fullName, .email]
            apple.nonce = nonce
            let coordinator = SignInCoordinator(session: session, window: controller.view.window)
            let authorization = ASAuthorizationController(authorizationRequests: [apple])
            authorization.delegate = coordinator
            authorization.presentationContextProvider = coordinator
            session.hold(coordinator)
            authorization.performRequests()
        }
    }

    /// The system requires its own button for Sign in with Apple.
    func control(for request: AskRequest, run: @escaping @MainActor () -> Void) -> UIControl? {
        guard case .signIn = request else { return nil }
        let button = ASAuthorizationAppleIDButton(type: .signIn, style: .black)
        button.addAction(UIAction { _ in run() }, for: .touchUpInside)
        return button
    }
}

@MainActor
private final class SignInCoordinator: NSObject, ASAuthorizationControllerDelegate, ASAuthorizationControllerPresentationContextProviding {
    private let session: AskSession
    private weak var window: UIWindow?

    init(session: AskSession, window: UIWindow?) {
        self.session = session
        self.window = window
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
