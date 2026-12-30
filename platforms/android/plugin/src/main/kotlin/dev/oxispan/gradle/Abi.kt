package dev.oxispan.gradle

import org.gradle.api.GradleException

/** A kind of processor that the Rust side is built for: Android's name for it, and Rust's. */
enum class Abi(val tag: String, val triple: String) {
    Arm64("arm64-v8a", "aarch64-linux-android"),
    X86("x86_64", "x86_64-linux-android");

    /** Where cargo reads which linker to use for it. */
    val linker get() = "CARGO_TARGET_${triple.uppercase().replace('-', '_')}_LINKER"

    companion object {
        /**
         * What to build. A release is for phones, and all of them are ARM. A debug build is for the device at hand,
         * whose names Android gives in order of preference, separated by commas; with no name, for a phone.
         */
        fun of(release: Boolean, device: String): Abi {
            if (release || device.isBlank()) return Arm64
            return device.split(',').firstNotNullOfOrNull { name -> entries.find { it.tag == name.trim() } }
                ?: throw GradleException("Oxispan builds for ${entries.joinToString(" and ") { it.tag }}, not for $device")
        }
    }
}
