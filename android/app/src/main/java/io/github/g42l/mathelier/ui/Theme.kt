package io.github.g42l.mathelier.ui

import androidx.compose.foundation.isSystemInDarkTheme
import androidx.compose.material3.ColorScheme
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.darkColorScheme
import androidx.compose.material3.lightColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.CompositionLocalProvider
import androidx.compose.runtime.remember
import androidx.compose.runtime.staticCompositionLocalOf
import androidx.compose.ui.graphics.Color
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.core.word

// Ink, paper and amber, from the app icon.
private val Light = lightColorScheme(
    primary = Color(0xFF16304A),
    onPrimary = Color.White,
    primaryContainer = Color(0xFFF9DD9C),
    onPrimaryContainer = Color(0xFF16304A),
    secondaryContainer = Color(0xFFF9DD9C),
    onSecondaryContainer = Color(0xFF16304A),
    background = Color(0xFFFFFDF7),
    onBackground = Color(0xFF1B1F24),
    surface = Color(0xFFFFFDF7),
    onSurface = Color(0xFF1B1F24),
    surfaceVariant = Color(0xFFF1ECDF),
    onSurfaceVariant = Color(0xFF55595F),
    outline = Color(0xFF8A8778),
    outlineVariant = Color(0xFFDDD7C6),
)

private val Dark = darkColorScheme(
    primary = Color(0xFFF2B22E),
    onPrimary = Color(0xFF16202B),
    primaryContainer = Color(0xFF5A430E),
    onPrimaryContainer = Color(0xFFFFE7B3),
    secondaryContainer = Color(0xFF5A430E),
    onSecondaryContainer = Color(0xFFFFE7B3),
    background = Color(0xFF10161D),
    onBackground = Color(0xFFE8E6DF),
    surface = Color(0xFF10161D),
    onSurface = Color(0xFFE8E6DF),
    surfaceVariant = Color(0xFF232B35),
    onSurfaceVariant = Color(0xFFB4B8BD),
    outline = Color(0xFF7C838B),
    outlineVariant = Color(0xFF343D48),
)

internal val LightCurves = listOf(0xFF1F5FAE, 0xFFC8372D, 0xFF1E8449, 0xFF8E44AD, 0xFFA8650A, 0xFF117A8B).map(::Color)
private val DarkCurves = listOf(0xFF7DB3F5, 0xFFFF8A7E, 0xFF6FD394, 0xFFD29BEA, 0xFFF2B22E, 0xFF63CFE0).map(::Color)

enum class Look(private val english: String) {
    System(word("Like the phone")), Light(word("Light")), Dark(word("Dark"));

    val label get() = tr(english)
}

@Composable
fun Look.isDark() = when (this) {
    Look.System -> isSystemInDarkTheme()
    Look.Light -> false
    Look.Dark -> true
}

val LocalDark = staticCompositionLocalOf { false }

@Composable
fun curveColor(index: Int): Color {
    val colors = if (LocalDark.current) DarkCurves else LightCurves
    return colors[index % colors.size]
}

internal fun schemeFor(accent: Color, dark: Boolean): ColorScheme {
    val scheme = if (dark) Dark else Light
    return if (accent == Gold) scheme else scheme.accented(accent, dark)
}

@Composable
fun MathelierTheme(dark: Boolean, accent: Color = Gold, content: @Composable () -> Unit) {
    val scheme = remember(accent, dark) { schemeFor(accent, dark) }
    CompositionLocalProvider(LocalDark provides dark) {
        MaterialTheme(colorScheme = scheme, content = content)
    }
}
