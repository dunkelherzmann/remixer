package com.herbertcisneros.herbsremixer.theme

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.Immutable
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color

/*
 * Android's own colours, measured from its Files app on the test emulator (design/files-app.sh; every value and
 * whether it was measured or derived is in design/references.md, Colours, and design/mockups.py's LIGHT and DARK).
 * Light and dark follow the phone's setting. Material You's wallpaper colours are not used: the Files app doesn't.
 */

/** The colours Material's scheme has no slot for. */
@Immutable
data class RemixerColors(
    /** Links and selected text: the Files app's accent (`acc`). Filled buttons use the scheme's primary (`accfill`). */
    val link: Color,
    /** A split point to check, a length that's off, an unmatched track (`warn`) and its background (`warnbg`). */
    val warn: Color,
    val warnBackground: Color,
    /** Done (`ok`): the Files app's green. */
    val ok: Color,
    /** Faint text and dim controls (`faint`, `off`). */
    val faint: Color,
    val off: Color,
    /** The waveform and its selected stretch (`wave`, `wavesel`, `band`). */
    val wave: Color,
    val waveSelected: Color,
    val band: Color,
    /** The snackbar's action: Material's inverse primary. */
    val snackbarAction: Color,
)

val LightRemixer = RemixerColors(
    link = Color(0xFF1E88E5), warn = Color(0xFFB06400), warnBackground = Color(0xFFFCEFDC), ok = Color(0xFF34A853),
    faint = Color(0xFF9AA0A6), off = Color(0xFFBDC1C6), wave = Color(0xFFA9B0B8), waveSelected = Color(0xFF5A9FE8),
    band = Color(0xFFE3F2FD), snackbarAction = Color(0xFF8AB4F8),
)

val DarkRemixer = RemixerColors(
    link = Color(0xFF8AB4F8), warn = Color(0xFFF0A43C), warnBackground = Color(0xFF3B2D16), ok = Color(0xFF81C995),
    faint = Color(0xFF80868B), off = Color(0xFF5F6368), wave = Color(0xFF5F6368), waveSelected = Color(0xFF8AB4F8),
    band = Color(0xFF394456), snackbarAction = Color(0xFF0B57D0),
)

val LightScheme: ColorScheme = lightColorScheme(
    primary = Color(0xFF1A73E8), onPrimary = Color.White,
    primaryContainer = Color(0xFFE3F2FD), onPrimaryContainer = Color(0xFF1A1B21),
    secondaryContainer = Color(0xFFE3F2FD), onSecondaryContainer = Color(0xFF1A1B21),
    background = Color.White, onBackground = Color(0xFF1A1B21),
    surface = Color.White, onSurface = Color(0xFF1A1B21),
    surfaceVariant = Color(0xFFF1F3F4), onSurfaceVariant = Color(0xFF5F6368),
    surfaceContainerLowest = Color.White, surfaceContainerLow = Color.White, surfaceContainer = Color.White,
    surfaceContainerHigh = Color.White, surfaceContainerHighest = Color(0xFFECEEF0),
    outline = Color(0xFFBDC1C6), outlineVariant = Color(0xFFE0E0E0),
    inverseSurface = Color(0xFF2F2F2F), inverseOnSurface = Color(0xFFF2F2F2), inversePrimary = Color(0xFF8AB4F8),
    error = Color(0xFFB3261E), onError = Color.White, scrim = Color.Black,
)

val DarkScheme: ColorScheme = darkColorScheme(
    primary = Color(0xFF8AB4F8), onPrimary = Color(0xFF202124),
    primaryContainer = Color(0xFF394456), onPrimaryContainer = Color(0xFFE3E2E9),
    secondaryContainer = Color(0xFF394456), onSecondaryContainer = Color(0xFFE3E2E9),
    background = Color(0xFF202124), onBackground = Color(0xFFE3E2E9),
    surface = Color(0xFF202124), onSurface = Color(0xFFE3E2E9),
    surfaceVariant = Color(0xFF303134), onSurfaceVariant = Color(0xFFBDBDBE),
    surfaceContainerLowest = Color(0xFF202124), surfaceContainerLow = Color(0xFF303134),
    surfaceContainer = Color(0xFF3C4043), surfaceContainerHigh = Color(0xFF3C4043),
    surfaceContainerHighest = Color(0xFF3C4043),
    outline = Color(0xFF5F6368), outlineVariant = Color(0xFF5E6267),
    inverseSurface = Color(0xFFE3E2E9), inverseOnSurface = Color(0xFF1A1B21), inversePrimary = Color(0xFF0B57D0),
    error = Color(0xFFF2B8B5), onError = Color(0xFF601410), scrim = Color.Black,
)

val LocalRemixerColors = staticCompositionLocalOf { LightRemixer }

/** The app's theme: the Files app's colours, light or dark as the phone is set. */
@Composable
fun RemixerTheme(dark: Boolean = isSystemInDarkTheme(), content: @Composable () -> Unit) {
    CompositionLocalProvider(LocalRemixerColors provides if (dark) DarkRemixer else LightRemixer) {
        MaterialTheme(colorScheme = if (dark) DarkScheme else LightScheme, content = content)
    }
}

/** The colours beyond Material's scheme, for the screen pieces: `Remixer.colors.warn`. */
object Remixer {
    val colors: RemixerColors
        @Composable get() = LocalRemixerColors.current
}
