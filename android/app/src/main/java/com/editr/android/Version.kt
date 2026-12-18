package com.editr.android

import android.content.Context

/**
 * Shown in Settings: the versionName in app/build.gradle.kts, which scripts/bump-version.sh sets
 * to the EditR desktop release this build was made for. Read from the installed package, so it
 * can't fall behind as a copy here did.
 */
object BuildConfigVersion {
    fun name(context: Context): String =
        runCatching { context.packageManager.getPackageInfo(context.packageName, 0).versionName }.getOrNull() ?: ""
}
