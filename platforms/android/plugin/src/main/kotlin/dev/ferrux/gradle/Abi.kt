package dev.ferrux.gradle

import org.gradle.api.GradleException

/**
 * One ABI the plugin can build Rust for, and everything cargo needs to build it.
 *
 * The ABI Android packages under `lib/`, the Rust target triple, the prefix of the NDK's clang
 * wrapper and cargo's linker variable are all here, together, so they cannot drift apart.
 */
internal enum class Abi(
    val tag: String,
    val triple: String,
    val clang: String,
    val linker: String,
) {
    Arm64(
        tag = "arm64-v8a",
        triple = "aarch64-linux-android",
        clang = "aarch64-linux-android",
        linker = "CARGO_TARGET_AARCH64_LINUX_ANDROID_LINKER",
    ),
    X86_64(
        tag = "x86_64",
        triple = "x86_64-linux-android",
        clang = "x86_64-linux-android",
        linker = "CARGO_TARGET_X86_64_LINUX_ANDROID_LINKER",
    );

    companion object {
        /** What a release contains, and what a debug build uses unless something asks for another. */
        val Default: Abi = Arm64

        /** The ABI with this Android tag, which came from [forBuild]. */
        fun named(tag: String): Abi = entries.firstOrNull { it.tag == tag } ?: error("unknown ABI $tag")

        /** Release is always [Default]. Debug follows what the build asks for, list included. */
        fun forBuild(release: Boolean, requested: String?): Abi = if (release) Default else choose(requested)

        /**
         * The first supported ABI in [requested], or [Default] when it names none.
         *
         * Android Studio sends `android.injected.build.abi` as a comma-separated precedence list:
         * "When Android Studio sends multiple ABIs it is meant as a precedence list we build the
         * first one that is available in this project." (AGP, `AbiConfigurator.kt`). Anything else
         * that is unknown is a mistake, and says how to fix it.
         */
        fun choose(requested: String?): Abi {
            if (requested == null) return Default
            val names = requested.split(',').map(String::trim).filter(String::isNotEmpty)
            if (names.isEmpty()) return Default
            names.firstNotNullOfOrNull { name -> entries.firstOrNull { it.tag == name } }?.let { return it }
            throw GradleException(
                "Ferrux does not build ABI '$requested': use arm64-v8a or x86_64. " +
                    "Set -Pferrux.abi=arm64-v8a or -Pferrux.abi=x86_64, and add the Rust target " +
                    "with `rustup target add aarch64-linux-android` or " +
                    "`rustup target add x86_64-linux-android`.",
            )
        }
    }
}
