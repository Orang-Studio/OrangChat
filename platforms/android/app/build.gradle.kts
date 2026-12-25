import java.io.FileInputStream
import java.security.MessageDigest
import java.util.Date
import java.util.Properties
plugins {
    alias(libs.plugins.android.application)
    alias(libs.plugins.kotlin.android)
    alias(libs.plugins.kotlin.compose)
    alias(libs.plugins.kotlin.serialization)
    alias(libs.plugins.hilt)
    alias(libs.plugins.ksp)
    alias(libs.plugins.google.services)
}

val localProps = Properties().apply {
    rootProject.file("local.properties").takeIf { it.exists() }
        ?.let { load(FileInputStream(it)) }
}
val signingProps = Properties().apply {
    localProps.getProperty("signing.propertiesFile")
        ?.let(::File)
        ?.takeIf { it.exists() }
        ?.let { load(FileInputStream(it)) }
}
val hasSigning = signingProps.getProperty("storeFile")?.let { File(it).exists() } == true
val klipyApiKey = localProps.getProperty("klipy.apiKey")
    ?: System.getenv("KLIPY_API_KEY").orEmpty()
val storeShots = providers.gradleProperty("storeShots").isPresent
val updateBaseUrl = "https://chat.oranges.lt/download/android"
val updateDevBaseUrl = "$updateBaseUrl/dev"
android {
    namespace = "lt.oranges.orangchat"
    compileSdk = 36

    defaultConfig {
        applicationId = "lt.oranges.orangchat"
        minSdk = 31
        targetSdk = 36
        versionCode = 100
        versionName = "1.5.3"
        buildConfigField("String", "KLIPY_API_KEY", "\"$klipyApiKey\"")
        vectorDrawables { useSupportLibrary = true }
    }

    signingConfigs {
        if (hasSigning) {
            create("release") {
                storeFile = file(signingProps.getProperty("storeFile"))
                storePassword = signingProps.getProperty("storePassword")
                keyAlias = signingProps.getProperty("keyAlias")
                keyPassword = signingProps.getProperty("keyPassword")
                enableV2Signing = true
                enableV3Signing = true
            }
        }
    }

    buildTypes {
        debug {
            buildConfigField("String", "API_BASE_URL", "\"https://chat.oranges.lt/api/\"")
            buildConfigField("String", "SOCKET_URL", "\"https://chat.oranges.lt\"")
            buildConfigField("String", "UPDATE_MANIFEST_URL_STABLE", "\"$updateBaseUrl/update.json\"")
            buildConfigField("String", "UPDATE_MANIFEST_URL_DEV", "\"$updateDevBaseUrl/update.json\"")
            buildConfigField("String", "UPDATE_CHANNEL_DEFAULT", "\"stable\"")
        }
        create("stable") {
            isMinifyEnabled = true
            isShrinkResources = true
            ndk {
                abiFilters += listOf("arm64-v8a", "armeabi-v7a")
            }
            proguardFiles(getDefaultProguardFile("proguard-android-optimize.txt"), "proguard-rules.pro")
            buildConfigField("String", "API_BASE_URL", "\"https://chat.oranges.lt/api/\"")
            buildConfigField("String", "SOCKET_URL", "\"https://chat.oranges.lt\"")
            buildConfigField("String", "UPDATE_MANIFEST_URL_STABLE", "\"$updateBaseUrl/update.json\"")
            buildConfigField("String", "UPDATE_MANIFEST_URL_DEV", "\"$updateDevBaseUrl/update.json\"")
            buildConfigField("String", "UPDATE_CHANNEL_DEFAULT", "\"stable\"")
            if (hasSigning) signingConfig = signingConfigs.getByName("release")
        }
        create("dev") {
            isMinifyEnabled = false
            isShrinkResources = false
            ndk {
                abiFilters += listOf("arm64-v8a", "armeabi-v7a")
            }
            buildConfigField("String", "API_BASE_URL", "\"https://chat.oranges.lt/api/\"")
            buildConfigField("String", "SOCKET_URL", "\"https://chat.oranges.lt\"")
            buildConfigField("String", "UPDATE_MANIFEST_URL_STABLE", "\"$updateBaseUrl/update.json\"")
            buildConfigField("String", "UPDATE_MANIFEST_URL_DEV", "\"$updateDevBaseUrl/update.json\"")
            buildConfigField("String", "UPDATE_CHANNEL_DEFAULT", "\"dev\"")
            if (hasSigning) signingConfig = signingConfigs.getByName("release")
        }
    }

    // the app has its own language picker, so play has to install every language
    bundle {
        language {
            enableSplit = false
        }
    }

    flavorDimensions += "distribution"
    productFlavors {
        create("foss") {
            dimension = "distribution"
            isDefault = true
        }
        create("play") {
            dimension = "distribution"
        }
    }

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }
    kotlinOptions {
        jvmTarget = "17"
    }
    buildFeatures {
        compose = true
        buildConfig = true
    }
    packaging {
        dex {
            useLegacyPackaging = true
        }
        jniLibs {
            useLegacyPackaging = true
        }
        resources {
            excludes += "/META-INF/{AL2.0,LGPL2.1}"
        }
    }
    lint {
        checkTestSources = false
    }
    // store pictures only render when asked, ./gradlew testPlayDebugUnitTest -PstoreShots
    if (storeShots) {
        sourceSets["test"].java.setSrcDirs(listOf("src/storeShots/java"))
        testOptions.unitTests {
            isIncludeAndroidResources = true
            all {
                it.maxHeapSize = "1536m"
                it.systemProperty("storeShots.out", providers.gradleProperty("storeShots").get())
                // nothing may reach the live server
                for (scheme in listOf("http", "https")) {
                    it.systemProperty("$scheme.proxyHost", "127.0.0.1")
                    it.systemProperty("$scheme.proxyPort", "9")
                }
                it.systemProperty("storeShots.photos", file("src/storeShots/photos").path)
            }
        }
    }
}

dependencies {
    implementation(libs.androidx.core.ktx)
    implementation(libs.androidx.lifecycle.runtime.ktx)
    implementation(libs.androidx.lifecycle.viewmodel.compose)
    implementation(libs.androidx.lifecycle.runtime.compose)
    implementation(libs.androidx.lifecycle.process)
    implementation(libs.androidx.activity.compose)
    implementation(platform(libs.androidx.compose.bom))
    implementation(libs.androidx.ui)
    implementation(libs.androidx.ui.graphics)
    implementation(libs.androidx.ui.tooling.preview)
    implementation(libs.androidx.material3)
    implementation(libs.androidx.ui.text.google.fonts)
    implementation(libs.androidx.material.icons.extended)
    debugImplementation(libs.androidx.ui.tooling)
    implementation(libs.androidx.navigation.compose)
    implementation(libs.hilt.android)
    ksp(libs.hilt.compiler)
    implementation(libs.hilt.navigation.compose)
    implementation(libs.retrofit)
    implementation(libs.retrofit.serialization.converter)
    implementation(libs.okhttp)
    implementation(libs.okhttp.logging)
    implementation(libs.kotlinx.serialization.json)
    implementation(libs.kotlinx.coroutines.android)
    implementation(libs.socketio.client)
    implementation(libs.firebase.messaging)
    implementation(libs.livekit.android)
    // its audio visualizer library is unused and has no 16 KB page support, which Google Play requires
    implementation(libs.livekit.compose) {
        exclude(group = "com.github.paramsen", module = "noise")
    }
    implementation(libs.media3.exoplayer)
    implementation(libs.media3.datasource)
    implementation(libs.media3.database)
    implementation(libs.coil.compose)
    implementation(libs.coil.gif)
    implementation(libs.coil.video)
    implementation(libs.coil.svg)
    implementation(libs.datastore.preferences)
    implementation(libs.security.crypto)
    implementation(libs.androidx.credentials)
    implementation(libs.androidx.credentials.play.services)
    implementation(libs.zxing.core)
    implementation(libs.androidx.camera.core)
    implementation(libs.androidx.camera.camera2)
    implementation(libs.androidx.camera.lifecycle)
    implementation(libs.androidx.camera.view)
    implementation(libs.androidx.appcompat)
    implementation(libs.image.cropper)
    implementation(libs.photo.editor)
    testImplementation(libs.junit)
    if (storeShots) {
        testImplementation(platform(libs.androidx.compose.bom))
        testImplementation(libs.androidx.ui.test.junit4)
        testImplementation(libs.robolectric)
        testImplementation(libs.roborazzi)
        testImplementation(libs.roborazzi.compose)
    }
}

val publishUpdate by tasks.registering {
    group = "publishing"
    description = "Publish the signed stable APK + update.json to the web root."
    dependsOn("assembleFossStable")
    val apkFile = layout.buildDirectory.file("outputs/apk/foss/stable/app-foss-stable.apk")
    val versionCode = android.defaultConfig.versionCode!!
    val versionName = android.defaultConfig.versionName!!
    val baseUrl = updateBaseUrl
    val targetDir = File("/var/www/chat.oranges.lt/download/android")
    val apkName = "orangchat-$versionName.apk"
    val changelogSource = project.file("changelog/$versionName.txt")
    val changelogName = "changelog-$versionName.txt"
    doLast {
        val apk = apkFile.get().asFile
        require(changelogSource.isFile) {
            "Write the release notes first: $changelogSource"
        }
        require(apk.exists()) {
            "No signed APK at $apk. Without signing.propertiesFile in local.properties " +
                "the release build is unsigned and cannot be installed."
        }
        val sha256 = MessageDigest.getInstance("SHA-256")
            .digest(apk.readBytes())
            .joinToString("") { "%02x".format(it) }
        targetDir.mkdirs()
        apk.copyTo(File(targetDir, apkName), overwrite = true)
        changelogSource.copyTo(File(targetDir, changelogName), overwrite = true)
        File(targetDir, "update.json").writeText(
            """
            {
              "versionCode": $versionCode,
              "versionName": "$versionName",
              "apkUrl": "$baseUrl/$apkName",
              "changelogUrl": "$baseUrl/$changelogName",
              "size": ${apk.length()},
              "sha256": "$sha256"
            }
            """.trimIndent() + "\n",
        )
        logger.lifecycle("Published $apkName - versionCode $versionCode, ${apk.length() / 1024} KiB")
        logger.lifecycle("  -> $targetDir")
    }
}

val publishDevBuild by tasks.registering {
    group = "publishing"
    description = "Publish the signed, unminified dev APK + update.json to the web root."
    dependsOn("assembleFossDev")
    val apkFile = layout.buildDirectory.file("outputs/apk/foss/dev/app-foss-dev.apk")
    val versionCode = android.defaultConfig.versionCode!!
    val versionName = android.defaultConfig.versionName!!
    val baseUrl = updateDevBaseUrl
    val targetDir = File("/var/www/chat.oranges.lt/download/android/dev")
    val apkName = "orangchat-dev-$versionName.apk"
    val changelogName = "changelog-dev-$versionName.txt"
    doLast {
        val apk = apkFile.get().asFile
        require(apk.exists()) {
            "No signed APK at $apk. Without signing.propertiesFile in local.properties " +
                "the dev build is unsigned and cannot be installed."
        }
        val sha256 = MessageDigest.getInstance("SHA-256")
            .digest(apk.readBytes())
            .joinToString("") { "%02x".format(it) }
        targetDir.mkdirs()
        apk.copyTo(File(targetDir, apkName), overwrite = true)
        File(targetDir, changelogName).writeText(
            "OrangChat dev build $versionName (code $versionCode)\nBuilt ${Date()}\n",
        )
        File(targetDir, "update.json").writeText(
            """
            {
              "versionCode": $versionCode,
              "versionName": "$versionName",
              "apkUrl": "$baseUrl/$apkName",
              "changelogUrl": "$baseUrl/$changelogName",
              "size": ${apk.length()},
              "sha256": "$sha256"
            }
            """.trimIndent() + "\n",
        )
        logger.lifecycle("Published $apkName - versionCode $versionCode, ${apk.length() / 1024} KiB")
        logger.lifecycle("  -> $targetDir")
    }
}