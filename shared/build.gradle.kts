import org.jetbrains.kotlin.gradle.dsl.JvmTarget
import org.jetbrains.kotlin.gradle.plugin.mpp.apple.XCFramework

plugins {
    alias(libs.plugins.kotlin.multiplatform)
    alias(libs.plugins.android.kotlin.multiplatform.library)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.compose.multiplatform)
}

// Embed the same public-domain land grid in the static iOS framework and Android.
// The dashboard can draw on the first frame without file I/O or a location request.
val globeSource = layout.buildDirectory.dir("generated/nimboGlobe")
val generateGlobe by tasks.registering {
    val mapFile = rootProject.layout.projectDirectory.file("assets/geo/nimbo-world-map.json")
    inputs.file(mapFile)
    outputs.dir(globeSource)
    doLast {
        val map = groovy.json.JsonSlurper().parse(mapFile.asFile) as Map<*, *>
        val data = groovy.json.JsonOutput.toJson(map.filterKeys { it == "land" || it == "countries" || it == "grid" || it == "timezones" })
        val file = globeSource.get().file("NimboGlobeData.kt").asFile
        file.parentFile.mkdirs()
        file.writeText("package com.danila.nimbo.shared.ui\ninternal const val globeData = \"\"\"$data\"\"\"\n")
    }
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
        commonMain { kotlin.srcDir(generateGlobe) }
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
