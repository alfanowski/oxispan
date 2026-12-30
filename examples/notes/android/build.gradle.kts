plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.kotlin.compose) apply false
    id("dev.oxispan.rust")
}

android {
    namespace = "dev.oxispan.notes"
    compileSdk { version = release(37) }
    ndkVersion = libs.versions.ndk.get()
    defaultConfig {
        applicationId = "dev.oxispan.notes"
        minSdk = 26
        targetSdk = 37
        versionCode = 1
        versionName = "0.0.0"
        testInstrumentationRunner = "androidx.test.runner.AndroidJUnitRunner"
    }
    buildTypes {
        release {
            isMinifyEnabled = true
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"))
        }
    }
}

dependencies {
    implementation(project(":oxispan"))
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.test)
    androidTestImplementation(libs.test.runner)
}

rust {
    library = "notes"
    target = layout.projectDirectory.dir("../../../target")
}
