plugins {
    alias(libs.plugins.android.library)
    alias(libs.plugins.kotlin.compose)
}

android {
    namespace = "dev.oxispan"
    compileSdk { version = release(37) }
    resourcePrefix = "oxispan_"
    defaultConfig {
        minSdk = 26
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildFeatures { compose = true }
    // The tree holds snapshot state, which is Parcelable even off a device.
    testOptions { unitTests.isReturnDefaultValues = true }
}

kotlin {
    compilerOptions {
        optIn.addAll(
            "androidx.compose.material3.ExperimentalMaterial3Api",
            "androidx.compose.material3.ExperimentalMaterial3ExpressiveApi",
        )
    }
}

dependencies {
    // An app extends an activity of ours, so it sees the one we extend.
    api(libs.activity.compose)
    // An app's own drawings are Compose, with the versions that this library was built with.
    api(platform(libs.compose.bom))
    api(libs.compose.material3)
    implementation(libs.compose.navigation.suite)
    implementation(libs.compose.adaptive)
    implementation(libs.navigation3)
    implementation(libs.coil.compose)
    implementation(libs.coil.network)
    // The ask directory's provider, the system screens' Custom Tabs, and WebView profiles.
    implementation(libs.core)
    implementation(libs.browser)
    implementation(libs.webkit)
    testImplementation(libs.junit)
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.test)
    androidTestImplementation(libs.compose.test.manifest)
    androidTestImplementation(libs.test.runner)
}
