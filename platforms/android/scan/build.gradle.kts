plugins {
    alias(libs.plugins.android.library)
}

android {
    namespace = "dev.oxispan.askscan"
    compileSdk { version = release(37) }
    defaultConfig { minSdk = 26 }
}

dependencies {
    // Its screen is one of those an app gives to the renderer.
    api(project(":oxispan"))
    implementation(libs.core)
    implementation(libs.mlkit.document.scanner)
}
