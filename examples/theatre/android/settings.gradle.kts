pluginManagement {
    includeBuild("../../../platforms/android/plugin")
    repositories {
        google()
        mavenCentral()
        gradlePluginPortal()
    }
}

dependencyResolutionManagement {
    repositories {
        google()
        mavenCentral()
    }
    versionCatalogs {
        create("libs") { from(files("../../../platforms/android/libs.versions.toml")) }
    }
}

rootProject.name = "theatre"

include(":oxispan")
project(":oxispan").projectDir = file("../../../platforms/android")
