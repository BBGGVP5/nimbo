import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.plugin.mpp.apple.XCFramework

plugins {
    alias(libs.plugins.kotlin.multiplatform)
    alias(libs.plugins.android.kotlin.multiplatform.library)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.compose.multiplatform)
}

kotlin {
    val iosOnlyBuild = providers.gradleProperty("nimboIosOnly").orNull == "true"

    android {
        namespace = "com.danila.nimbo.shared"
        compileSdk = 37
        minSdk = 29

        withHostTest { }

        compilerOptions {
            jvmTarget.set(JvmTarget.JVM_17)
        }
    }

    if (!iosOnlyBuild) {
        jvm("desktop") {
            compilerOptions {
                jvmTarget.set(JvmTarget.JVM_17)
            }
        }
    }

    // iOS can never be built on Windows, but declaring the targets still makes
    // every Android Studio sync prepare Kotlin/Native for them. macOS and Linux
    // (CI, xtool export) keep them.
    if (!System.getProperty("os.name").startsWith("Windows")) {
        val iosFramework = XCFramework("NimboShared")
        listOf(iosArm64(), iosSimulatorArm64()).forEach { target ->
            target.binaries.framework {
                baseName = "NimboShared"
                isStatic = true
                iosFramework.add(this)
            }
        }
    }

    sourceSets {
        commonMain.dependencies {
            implementation(libs.kotlinx.serialization.json)
            implementation(libs.kotlinx.coroutines.core)
            implementation(compose.runtime)
            implementation(compose.components.resources)
            implementation(compose.foundation)
            implementation(compose.ui)
            implementation(compose.material3)
            implementation(compose.materialIconsExtended)
        }
        commonTest.dependencies {
            implementation(kotlin("test"))
            implementation(libs.kotlinx.coroutines.core)
        }
        if (!iosOnlyBuild) {
            getByName("desktopTest").dependencies {
                implementation(compose.desktop.currentOs)
            }
        }
    }
}

compose.resources {
    packageOfResClass = "com.danila.nimbo.shared.resources"
}
