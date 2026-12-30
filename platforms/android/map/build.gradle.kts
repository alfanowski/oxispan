plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "dev.oxispan.map"
    compileSdk { version = release(37) }
    defaultConfig { minSdk = 26 }
    buildFeatures { compose = true }
}

dependencies {
    // Its view is one of the view words that an app links.
    api(project(":oxispan"))
    implementation(libs.maps.compose)
}
