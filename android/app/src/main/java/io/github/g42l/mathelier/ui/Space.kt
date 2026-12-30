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
import androidx.compose.ui.layout.Layout
import androidx.compose.ui.layout.Measurable
import androidx.compose.ui.layout.Placeable
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp

/** The space for the app, not counting a keyboard, which comes and goes. */
class Space(val width: Dp, val height: Dp) {
    /**
     * A phone on its side, an unfolded one or a tablet: things go beside each
     * other instead of below each other. Some unfold to a square.
     */
    val wide = width >= 600.dp && width > height * 0.9f

    /** For the keypad, or for lists. */
    val side = (width * 0.42f).coerceIn(300.dp, 460.dp)
}

val LocalSpace = compositionLocalOf { Space(411.dp, 891.dp) }

/** [work] with something beside it. Only for wide spaces. */
@Composable
fun Beside(side: (@Composable () -> Unit)?, sideWidth: Dp = LocalSpace.current.side, work: @Composable RowScope.() -> Unit) {
    Row(Modifier.fillMaxSize()) {
        work()
        if (side != null) {
            VerticalDivider()
            Box(Modifier.width(sideWidth).fillMaxHeight()) { side() }
        }
    }
}

/**
 * The parts of a screen. When a phone unfolds or a window changes, they only
 * move: it is the same composition, so nothing that is open, typed or scrolled
 * gets lost.
 *
 * Upright, [top], [work], [side] and [below] are below each other. In a wide
 * space, [side] is at the right, together with [top] and, with [belowAtSide],
 * [below].
 */
@Composable
fun Parts(
    work: @Composable () -> Unit,
    side: (@Composable () -> Unit)? = null,
    top: @Composable () -> Unit = {},
    below: @Composable () -> Unit = {},
    belowAtSide: Boolean = false,
    sideWidth: Dp = LocalSpace.current.side,
    /** How much of the height is for [side] when upright, or as much as it needs. */
    sideShare: Float? = null,
) {
    val wide = LocalSpace.current.wide
    val hasSide = side != null || belowAtSide
    val line: @Composable () -> Unit = { if (wide && hasSide) VerticalDivider() }
    Layout(listOf(top, work, side ?: {}, below, line), Modifier.fillMaxSize()) { (tops, works, sides, belows, lines), space ->
        val (width, height) = space.maxWidth to space.maxHeight
        fun List<Measurable>.at(width: Int, height: Int, fixed: Boolean = false) = map {
            it.measure(Constraints(width, width, if (fixed) height.coerceAtLeast(0) else 0, height.coerceAtLeast(0)))
        }
        fun List<Placeable>.height() = sumOf { it.height }
        fun Placeable.PlacementScope.stack(x: Int, vararg parts: List<Placeable>) {
            var y = 0
            for (part in parts.flatMap { it }) {
                part.place(x, y)
                y += part.height
            }
        }
        if (wide) {
            val edge = if (hasSide) 1.dp.roundToPx() else 0
            val right = if (hasSide) sideWidth.roundToPx().coerceAtMost(width - edge) else 0
            val left = width - right - edge
            val t = tops.at(if (hasSide) right else left, height)
            val b = belows.at(if (belowAtSide) right else left, if (belowAtSide) height - t.height() else height)
            val s = sides.at(right, height - t.height(), fixed = true)
            val w = works.at(left, if (belowAtSide) height else height - b.height(), fixed = true)
            val l = lines.map { it.measure(Constraints.fixed(edge, height)) }
            layout(width, height) {
                if (belowAtSide) {
                    stack(0, w)
                    stack(left + edge, t, b)
                } else {
                    stack(0, w, b)
                    stack(left + edge, t, s)
                }
                stack(left, l)
            }
        } else {
            val t = tops.at(width, height)
            val b = belows.at(width, height - t.height())
            val free = height - t.height() - b.height()
            val s = if (sideShare == null) sides.at(width, free) else sides.at(width, (free * sideShare).toInt(), fixed = true)
            val w = works.at(width, free - s.height(), fixed = true)
            layout(width, height) { stack(0, t, w, s, b) }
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
