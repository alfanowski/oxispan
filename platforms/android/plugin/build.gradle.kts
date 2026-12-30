plugins {
    `kotlin-dsl`
}

dependencies {
    // The app brings the Android plugin itself, and its version is the one that counts.
    compileOnly(libs.android.gradle.api)
    testImplementation(libs.junit)
}

gradlePlugin {
    plugins.register("rust") {
        id = "dev.oxispan.rust"
        implementationClass = "dev.oxispan.gradle.RustPlugin"
    }
}
