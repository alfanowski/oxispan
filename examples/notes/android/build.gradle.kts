import javax.inject.Inject
import org.gradle.process.ExecOperations

plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.android.library) apply false
    alias(libs.plugins.kotlin.compose) apply false
}

android {
    namespace = "dev.ferrux.notes"
    compileSdk { version = release(37) }
    ndkVersion = "28.2.13676358"
    defaultConfig {
        applicationId = "dev.ferrux.notes"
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
    implementation(project(":ferrux"))
    androidTestImplementation(platform(libs.compose.bom))
    androidTestImplementation(libs.compose.test)
    androidTestImplementation(libs.test.runner)
}

/** Builds the Rust side for 64-bit ARM: every current phone, and the emulator on an ARM computer. */
abstract class CargoBuild @Inject constructor(
    private val processes: ExecOperations,
    private val files: FileSystemOperations,
) : DefaultTask() {
    /** The directory of the app's Cargo.toml. */
    @get:Internal
    abstract val crate: DirectoryProperty

    /** Where cargo keeps what it builds. */
    @get:Internal
    abstract val target: DirectoryProperty

    @get:Internal
    abstract val ndk: DirectoryProperty

    @get:Input
    abstract val minSdk: Property<Int>

    @get:Input
    abstract val release: Property<Boolean>

    @get:OutputDirectory
    abstract val libraries: DirectoryProperty

    init {
        outputs.upToDateWhen { false } // Cargo knows better, and says so quickly.
    }

    @TaskAction
    fun build() {
        // Android Studio does not read the shell's PATH, where rustup puts cargo.
        val installed = File(System.getProperty("user.home"), ".cargo/bin/cargo")
        val host = ndk.dir("toolchains/llvm/prebuilt").get().asFile.listFiles().orEmpty().single(File::isDirectory)
        processes.exec {
            workingDir(crate.get().asFile)
            environment("CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER", "$host/bin/$TRIPLE${minSdk.get()}-clang")
            // Only here is the app a shared library, so only here does it say so.
            commandLine(if (installed.exists()) installed else "cargo", "rustc", "--lib", "--crate-type", "cdylib")
            args("--target", TRIPLE, "--target-dir", target.get().asFile)
            if (release.get()) args("--release")
        }
        files.sync {
            from(target.dir("$TRIPLE/${if (release.get()) "release" else "debug"}")) { include("libnotes.so") }
            into(libraries.dir("arm64-v8a"))
            rename { "libferrux.so" } // The name the renderer loads, whatever the app is called.
        }
    }

    private companion object {
        const val TRIPLE = "aarch64-linux-android"
    }
}

androidComponents {
    onVariants { variant ->
        val cargo = tasks.register<CargoBuild>("cargo${variant.name.replaceFirstChar(Char::uppercase)}") {
            crate = layout.projectDirectory.dir("..")
            target = layout.projectDirectory.dir("../../../target")
            ndk = sdkComponents.ndkDirectory
            minSdk = variant.minSdk.apiLevel
            release = variant.buildType != "debug"
        }
        variant.sources.jniLibs?.addGeneratedSourceDirectory(cargo, CargoBuild::libraries)
    }
}
