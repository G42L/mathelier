package io.github.g42l.mathelier.ui

import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.RowScope
import androidx.compose.foundation.layout.fillMaxHeight
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.width
import androidx.compose.foundation.layout.widthIn
import androidx.compose.material3.VerticalDivider
import androidx.compose.runtime.Composable
import androidx.compose.runtime.compositionLocalOf
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** The space for the app, not counting a keyboard, which comes and goes. */
class Frame(val width: Dp, val height: Dp) {
    /**
     * A phone on its side or a tablet: things go beside each other instead of
     * below each other.
     */
    val wide = width >= 600.dp && width > height

    /** For the keypad, or for lists. */
    val side = (width * 0.42f).coerceIn(300.dp, 460.dp)
}

val LocalFrame = compositionLocalOf { Frame(411.dp, 891.dp) }

/** [work] with something beside it. Only for wide frames. */
@Composable
fun Beside(side: (@Composable () -> Unit)?, sideWidth: Dp = LocalFrame.current.side, work: @Composable RowScope.() -> Unit) {
    Row(Modifier.fillMaxSize()) {
        work()
        if (side != null) {
            VerticalDivider()
            Box(Modifier.width(sideWidth).fillMaxHeight()) { side() }
        }
    }
}

/** Keeps lines readable on large screens. */
@Composable
fun Centered(content: @Composable () -> Unit) {
    Box(Modifier.fillMaxSize(), contentAlignment = Alignment.TopCenter) {
        Box(Modifier.widthIn(max = 720.dp)) { content() }
    }
}
