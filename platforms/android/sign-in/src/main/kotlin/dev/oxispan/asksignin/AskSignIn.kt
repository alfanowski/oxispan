package dev.oxispan.asksignin

import android.content.MutableContextWrapper
import android.content.pm.PackageManager
import android.os.Build
import android.os.CancellationSignal
import android.util.Log
import androidx.activity.ComponentActivity
import androidx.core.content.ContextCompat
import androidx.credentials.CredentialManager
import androidx.credentials.CredentialManagerCallback
import androidx.credentials.GetCredentialRequest
import androidx.credentials.GetCredentialResponse
import androidx.credentials.exceptions.GetCredentialCancellationException
import androidx.credentials.exceptions.GetCredentialException
import androidx.credentials.exceptions.GetCredentialProviderConfigurationException
import androidx.credentials.exceptions.GetCredentialUnsupportedException
import androidx.credentials.exceptions.NoCredentialException
import com.google.android.libraries.identity.googleid.GetSignInWithGoogleOption
import com.google.android.libraries.identity.googleid.GoogleIdTokenCredential
import com.google.android.libraries.identity.googleid.GoogleIdTokenParsingException
import dev.oxispan.AskAnswer
import dev.oxispan.AskCredential
import dev.oxispan.AskRequest
import dev.oxispan.AskScreen
import dev.oxispan.AskSession
import dev.oxispan.Module
import dev.oxispan.Refusal
import dev.oxispan.Registry

/** Registers Google sign-in through Credential Manager. */
object AskSignIn : Module {
    override fun register(registry: Registry) {
        registry.register { request ->
            if (request !is AskRequest.SignIn) return@register null
            val screen: AskScreen = { session, activity -> signIn(request.nonce, session, activity) }
            screen
        }
    }
}

private fun signIn(nonce: String, session: AskSession, activity: ComponentActivity) {
    val clientId = serverClientId(activity)
    if (clientId == null) {
        Log.e("Oxispan", "sign_in needs the meta-data $SERVER_CLIENT_ID in the app's manifest")
        session.send(AskAnswer.Refused(Refusal.Unavailable))
        return
    }
    val option = GetSignInWithGoogleOption.Builder(clientId)
        .setNonce(nonce)
        .build()
    val request = GetCredentialRequest.Builder().addCredentialOption(option).build()
    val application = activity.applicationContext
    val signal = CancellationSignal()
    val host = MutableContextWrapper(activity)
    session.onHost { attached -> host.baseContext = attached ?: application }
    session.onClose { signal.cancel() }
    val executor = ContextCompat.getMainExecutor(application)
    val manager = CredentialManager.create(host)
    val callback = object : CredentialManagerCallback<GetCredentialResponse, GetCredentialException> {
        override fun onResult(result: GetCredentialResponse) {
            val answer = try {
                credential(result)
            } catch (error: GoogleIdTokenParsingException) {
                AskAnswer.failed(error)
            } catch (error: RuntimeException) {
                AskAnswer.failed(error)
            }
            session.send(answer)
        }

        override fun onError(e: GetCredentialException) {
            val answer = when (e) {
                is GetCredentialCancellationException -> AskAnswer.Cancelled
                is GetCredentialProviderConfigurationException,
                is GetCredentialUnsupportedException,
                is NoCredentialException -> AskAnswer.Refused(Refusal.Unavailable)
                else -> AskAnswer.failed(e)
            }
            session.send(answer)
        }
    }
    try {
        manager.getCredentialAsync(host, request, signal, executor, callback)
    } catch (error: RuntimeException) {
        session.send(AskAnswer.failed(error))
    }
}

private fun credential(result: GetCredentialResponse): AskAnswer {
    val credential = result.credential
    if (credential.type != GoogleIdTokenCredential.TYPE_GOOGLE_ID_TOKEN_CREDENTIAL) {
        return AskAnswer.Refused(Refusal.Failed)
    }
    val google = GoogleIdTokenCredential.createFrom(credential.data)
    return AskAnswer.Credential(
        AskCredential(
            identifier = google.uniqueId,
            name = google.displayName?.takeIf { it.isNotBlank() },
            email = google.email?.takeIf { it.isNotBlank() },
            token = google.idToken,
            code = null,
        ),
    )
}

private fun serverClientId(activity: ComponentActivity): String? {
    val manager = activity.packageManager
    val info = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
        manager.getApplicationInfo(
            activity.packageName,
            PackageManager.ApplicationInfoFlags.of(PackageManager.GET_META_DATA.toLong()),
        )
    } else {
        @Suppress("DEPRECATION")
        manager.getApplicationInfo(activity.packageName, PackageManager.GET_META_DATA)
    }
    return info.metaData?.getString(SERVER_CLIENT_ID)?.trim()?.takeIf { it.isNotEmpty() }
}

private const val SERVER_CLIENT_ID = "dev.oxispan.server_client_id"
