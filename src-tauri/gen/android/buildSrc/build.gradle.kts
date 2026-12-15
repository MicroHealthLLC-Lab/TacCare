plugins {
    `kotlin-dsl`
}

gradlePlugin {
    plugins {
        create("pluginsForCoolKids") {
            id = "rust"
            implementationClass = "RustPlugin"
        }
    }
}

repositories {
    google()
    mavenCentral()
}

dependencies {
    compileOnly(gradleApi())
    implementation("com.android.tools.build:gradle:9.5.2")
    // Must match the root build file. LiteRT-LM needs Kotlin 2.4.
    implementation("org.jetbrains.kotlin:kotlin-gradle-plugin:2.4.0")
}

