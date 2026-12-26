#! /usr/bin/env nu

# Builds target/plugin/supernote_snap.snplg, without Gradle, npm or JS.

const DIR = path self ..
const API = 27
const REACT = '0.79.2'

def main [
    --install (-i), # install it on the tablet connected with adb
    --replay, # can draw lines by itself, see src/preview/replay.rs
    --push (-p), # only copy it to MyStyle on the tablet, to install by hand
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
        (^cargo ndk --target arm64-v8a --platform $API build --release
            ...(if $replay { [--features replay] } else { [] }))
    }
    cp target/aarch64-linux-android/release/libsupernote_snap.so $libs

    let react_jar = $react | path join classes.jar
    let stubs = $out | path join stubs
    compile-java android/stubs $stubs [$jar $react_jar]
    let classes = $out | path join classes
    compile-java android/java $classes [$jar $react_jar $stubs]
    make-dex $tools $classes $stage $jar [$react_jar $stubs]

    pack-apk $tools $platform android/AndroidManifest.xml $stage ($bundle | path join app.npk)

    cp android/bundle.js ($bundle | path join supernote_snap.bundle)
    cp PluginConfig.json assets/icon_off.png $bundle

    let plugin = $out | path join supernote_snap.snplg
    do { cd $bundle; ^zip -qr $plugin . }
    print $plugin

    if $push or $install {
        ^adb push $plugin /sdcard/MyStyle/
    }

    if $install {
        install-plugin $tools $platform $jar ($out | path join installer)
    }
}

# Installs what was pushed before, with an app that only stays on the tablet for as long as it is
# needed.
def install-plugin [tools: path, platform: path, jar: path, work: path] {
    let installer = $work | path join installer.apk
    let classes = $work | path join classes
    let stage = $work | path join stage
    mkdir $stage

    compile-java android/installer/java $classes [$jar]
    make-dex $tools $classes $stage $jar []
    pack-apk $tools $platform android/installer/AndroidManifest.xml $stage $installer

    ^adb install -r $installer
    let result = (^adb shell am instrument -w
        -e path /sdcard/MyStyle/supernote_snap.snplg
        dev.plugininstaller/.Installer) | complete
    ^adb uninstall dev.plugininstaller

    if not ($result.stdout | str contains 'result=installed') {
        error make { msg: $'the tablet did not install the plugin: ($result.stdout)' }
    }
}

# Compiles all sources in a folder.
def compile-java [sources: path, classes: path, classpath: list<path>] {
    (^javac --release 11 -encoding UTF-8 -classpath ($classpath | str join ':') -d $classes
        ...(glob ($sources | path join ** *.java)))
}

# Turns classes into the classes.dex of an app. The classpath has what the tablet has already.
def make-dex [tools: path, classes: path, stage: path, jar: path, classpath: list<path>] {
    (^($tools | path join d8) --release --min-api $API --lib $jar
        ...($classpath | each { [--classpath $in] } | flatten)
        --output $stage ...(glob ($classes | path join ** *.class)))
}

# Makes a signed APK out of a folder with classes.dex and the like.
def pack-apk [tools: path, platform: path, manifest: path, stage: path, apk: path] {
    let work = $stage | path dirname
    let unsigned = $work | path join unsigned.apk
    let aligned = $work | path join aligned.apk
    (^($tools | path join aapt2) link -o $unsigned -I ($platform | path join android.jar)
        --manifest $manifest
        --min-sdk-version $API
        --target-sdk-version ($platform | path basename | str replace 'android-' ''))
    do { cd $stage; ^zip -qr $unsigned . }
    ^($tools | path join zipalign) -f -P 16 4 $unsigned $aligned

    let keystore = '~/.android/debug.keystore' | path expand
    if not ($keystore | path exists) {
        mkdir ($keystore | path dirname)
        (^keytool -genkeypair -noprompt -keystore $keystore -storepass android -keypass android
            -alias androiddebugkey -dname 'CN=Android Debug,O=Android,C=US'
            -keyalg RSA -keysize 2048 -validity 10000)
    }
    (^($tools | path join apksigner) sign --ks $keystore --ks-pass pass:android
        --v4-signing-enabled false --out $apk $aligned)
}
