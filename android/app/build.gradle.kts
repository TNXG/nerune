import java.util.Properties

// 1. 显式加载 local.properties 文件
val localProperties = Properties()
val localPropertiesFile = rootProject.file("local.properties")
if (localPropertiesFile.exists()) {
    localPropertiesFile.inputStream().use { localProperties.load(it) }
}

// 2. 提取 SDK 版本变量（从 local.properties 读取，读不到则使用安全的默认值）
val flutterCompileSdkVersion = localProperties.getProperty("flutter.compileSdkVersion")?.toInt() ?: 36
val flutterMinSdkVersion = localProperties.getProperty("flutter.minSdkVersion")?.toInt() ?: 29
val flutterTargetSdkVersion = localProperties.getProperty("flutter.targetSdkVersion")?.toInt() ?: 35

plugins {
    id("com.android.application")
    id("kotlin-android")
    // Flutter 脚本插件必须在 Android 和 Kotlin 插件之后应用
    id("dev.flutter.flutter-gradle-plugin")
}

android {
    // 这里的 namespace 保持你原本的设置
    namespace = "com.example.nerune"
    
    // 3. 使用我们上面提取的显式变量，不再直接使用 flutter.compileSdkVersion
    compileSdk = flutterCompileSdkVersion
    ndkVersion = flutter.ndkVersion

    compileOptions {
        sourceCompatibility = JavaVersion.VERSION_17
        targetCompatibility = JavaVersion.VERSION_17
    }

    kotlinOptions {
        jvmTarget = JavaVersion.VERSION_17.toString()
    }

    defaultConfig {
        applicationId = "com.example.nerune"
        
        // 4. 这里的 minSdk 必须 >= 29 才能匹配你的 rust_lib_nerune 库
        minSdk = flutterMinSdkVersion
        targetSdk = flutterTargetSdkVersion
        
        versionCode = flutter.versionCode
        versionName = flutter.versionName
    }

    buildTypes {
        release {
            // 注意：发布时请配置正确的签名
            signingConfig = signingConfigs.getByName("debug")
        }
    }
}

flutter {
    source = "../.."
}