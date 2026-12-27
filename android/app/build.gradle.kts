plugins {
    id("com.android.application")
    id("org.jetbrains.kotlin.android")
    id("org.jetbrains.kotlin.plugin.compose")
}

android {
    namespace = "ir.zoro.yadet"
    compileSdk = 35

    defaultConfig {
        applicationId = "ir.zoro.yadet"
        minSdk = 26
        targetSdk = 35
        versionCode = System.getenv("GITHUB_RUN_NUMBER")?.toIntOrNull() ?: 1
        versionName = "0.2.0"
    }
    // The key comes from repository secrets; it is never committed.
    val keystore = System.getenv("YADET_KEYSTORE_FILE")?.let { file(it) }?.takeIf { it.length() > 0 }
    signingConfigs {
        if (keystore != null) {
            create("personal") {
                storeFile = keystore
                storePassword = System.getenv("YADET_KEYSTORE_PASSWORD")
                keyAlias = "yadet"
                keyPassword = System.getenv("YADET_KEYSTORE_PASSWORD")
            }
        }
    }
    buildTypes {
        release {
            isMinifyEnabled = false
            signingConfig = signingConfigs.getByName(if (keystore != null) "personal" else "debug")
        }
    }
    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
        freeCompilerArgs += "-opt-in=androidx.compose.material3.ExperimentalMaterial3Api"
    }
    buildFeatures { compose = true }
    lint { checkReleaseBuilds = false }
}

dependencies {
    implementation(platform("androidx.compose:compose-bom:2024.12.01"))
    implementation("androidx.compose.ui:ui")
    implementation("androidx.compose.material3:material3")
    implementation("androidx.activity:activity-compose:1.9.3")
    implementation("androidx.core:core-ktx:1.15.0")
    implementation("androidx.work:work-runtime-ktx:2.10.0")
    // Offline QR scanning, without Google Play services.
    implementation("com.journeyapps:zxing-android-embedded:4.3.0")
}
