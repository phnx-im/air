import java.util.Properties
import java.io.FileInputStream

plugins {
    id("com.android.application")
    id("kotlin-android")
    id("org.jetbrains.kotlin.plugin.serialization") version "2.4.20"
    // The Flutter Gradle Plugin must be applied after the Android and Kotlin Gradle plugins.
    id("dev.flutter.flutter-gradle-plugin")
}

// Builds without Google Play Services and FCM, for F-Droid and Obtainium.
// Build with `just build-apk-foss`, which also sets the `AIR_FOSS` Dart define.
val foss = providers.gradleProperty("foss").map { it.toBoolean() }.getOrElse(false)
val pushSourceDir = if (foss) "src/foss" else "src/fcm"

if (!foss) {
    apply(plugin = "com.google.gms.google-services")
}

dependencies {
    if (!foss) {
        // Push notifications
        implementation(platform("com.google.firebase:firebase-bom:33.6.0"))
        implementation("com.google.firebase:firebase-messaging")
    }
    // Background work scheduling
    implementation("org.jetbrains.kotlinx:kotlinx-serialization-json:1.11.0")
    implementation("androidx.work:work-runtime-ktx:2.11.2")
    // Used directly by ShareActivity and Notifications
    implementation("androidx.activity:activity:1.12.4")
    implementation("androidx.core:core:1.18.0")
    implementation("org.jetbrains.kotlinx:kotlinx-coroutines-android:1.11.0")
    // Control how long we display the splash screen for
    implementation("androidx.core:core-splashscreen:1.0.1")
}

val keystoreProperties = Properties()
val keystorePropertiesFile = rootProject.file("key.properties")
if (keystorePropertiesFile.exists()) {
    keystoreProperties.load(FileInputStream(keystorePropertiesFile))
}

android {
    namespace = "ms.air"
    compileSdk = flutter.compileSdkVersion
    ndkVersion = flutter.ndkVersion

    buildFeatures {
        resValues = true
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_11
        targetCompatibility = JavaVersion.VERSION_11
    }

    defaultConfig {
        applicationId = "ms.air"
        // You can update the following values to match your application needs.
        // For more information, see: https://flutter.dev/to/review-gradle-config.
        minSdk = flutter.minSdkVersion
        targetSdk = flutter.targetSdkVersion
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    flavorDimensions += "default"
    productFlavors {
        create("staging") {
            dimension = "default"
            resValue(
                type = "string",
                name = "app_name",
                value = "Air (staging)"
            )
            applicationIdSuffix = ".staging"
        }
        create("production") {
            dimension = "default"
            resValue(
                type = "string",
                name = "app_name",
                value = "Air"
            )
            applicationIdSuffix = ""
        }
    }

    // Create a release signing configuration only if required keys are present
    signingConfigs {
        val keyAlias = keystoreProperties["keyAlias"] as? String ?: return@signingConfigs
        val keyPassword = keystoreProperties["keyPassword"] as? String ?: return@signingConfigs
        val storeFile = keystoreProperties["storeFile"]?.let { file(it) } ?: return@signingConfigs
        val storePassword = keystoreProperties["storePassword"] as? String ?: return@signingConfigs

        create("release") {
            this.keyAlias = keyAlias
            this.keyPassword = keyPassword
            this.storeFile = storeFile
            this.storePassword = storePassword
        }
    }

    buildTypes {
        release {
            signingConfig = signingConfigs.findByName("release") ?: signingConfigs.getByName("debug")
        }
    }
}

androidComponents {
    onVariants { variant ->
        variant.sources.java?.addStaticSourceDirectory("$pushSourceDir/kotlin")
        if (!foss) {
            variant.sources.manifests.addStaticManifestFile("src/fcm/AndroidManifest.xml")
        }
    }
}

flutter {
    source = "../.."
}

kotlin {
    compilerOptions {
        jvmTarget = org.jetbrains.kotlin.gradle.dsl.JvmTarget.JVM_11
    }
}
