plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "dev.oxispan.asksignin"
    compileSdk { version = release(37) }
    defaultConfig { minSdk = 26 }
}

dependencies {
    // Its screen is one of those an app gives to the renderer.
    api(project(":oxispan"))
    implementation(libs.core)
    implementation(libs.credentials)
    implementation(libs.credentials.play.services.auth)
    implementation(libs.googleid)
}
