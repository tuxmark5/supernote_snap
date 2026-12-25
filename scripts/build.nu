#! /usr/bin/env nu

# Builds target/plugin/supernote_snap.snplg, without Gradle, npm or JS.

const DIR = path self ..
const API = 27
const REACT = '0.79.2'

def main [
    --push (-p), # copy it to MyStyle on the tablet connected with adb
] {
    cd $DIR

    let sdk = $env.ANDROID_HOME? | default '/usr/lib/android-sdk'
    let ndk = $env.ANDROID_NDK_HOME? | default '/usr/lib/android-sdk/ndk/28.2.13676358'
    let tools = ls ($sdk | path join build-tools) | get name | sort --natural | last
    let platform = ls ($sdk | path join platforms) | get name | sort --natural | last
    let jar = $platform | path join android.jar
    let out = $DIR | path join target plugin
    let react = $DIR | path join target $'react-($REACT)'
    let stage = $out | path join stage
    let libs = $stage | path join lib arm64-v8a
    let bundle = $out | path join bundle

    rm -rf $out
    mkdir $libs $bundle

    # Only to compile against: the host has these classes.
    if not ($react | path join classes.jar | path exists) {
        mkdir $react
        let aar = $react | path join react.aar
        let base = 'https://repo1.maven.org/maven2/com/facebook/react/react-android'
        ^curl -fsSL -o $aar $'($base)/($REACT)/react-android-($REACT)-release.aar'
        ^unzip -qo $aar classes.jar -d $react
    }

    with-env { ANDROID_NDK_HOME: $ndk } {
        ^cargo ndk --target arm64-v8a --platform $API build --release
    }
    cp target/aarch64-linux-android/release/libsupernote_snap.so $libs

    let classes = $out | path join classes
    let stubs = $out | path join stubs
    let react_jar = $react | path join classes.jar
    (^javac --release 11 -encoding UTF-8 -classpath $'($jar):($react_jar)' -d $stubs
        ...(glob android/stubs/**/*.java))
    (^javac --release 11 -encoding UTF-8 -classpath $'($jar):($react_jar):($stubs)' -d $classes
        ...(glob android/java/**/*.java))
    (^($tools | path join d8) --release --min-api $API --lib $jar --classpath $react_jar
        --classpath $stubs
        --output $stage ...(glob ($classes | path join ** *.class)))

    let unsigned = $out | path join unsigned.apk
    let aligned = $out | path join aligned.apk
    (^($tools | path join aapt2) link -o $unsigned -I $jar
        --manifest android/AndroidManifest.xml
        --min-sdk-version $API
        --target-sdk-version ($platform | path basename | str replace 'android-' ''))
    do { cd $stage; ^zip -qr $unsigned lib classes.dex }
    ^($tools | path join zipalign) -f -P 16 4 $unsigned $aligned

    let keystore = '~/.android/debug.keystore' | path expand
    if not ($keystore | path exists) {
        mkdir ($keystore | path dirname)
        (^keytool -genkeypair -noprompt -keystore $keystore -storepass android -keypass android
            -alias androiddebugkey -dname 'CN=Android Debug,O=Android,C=US'
            -keyalg RSA -keysize 2048 -validity 10000)
    }
    (^($tools | path join apksigner) sign --ks $keystore --ks-pass pass:android
        --v4-signing-enabled false --out ($bundle | path join app.npk) $aligned)

    cp android/bundle.js ($bundle | path join supernote_snap.bundle)
    cp PluginConfig.json assets/icon.png assets/icon_on.png $bundle

    let plugin = $out | path join supernote_snap.snplg
    do { cd $bundle; ^zip -qr $plugin . }
    print $plugin

    if $push {
        ^adb push $plugin /sdcard/MyStyle/
    }
}
