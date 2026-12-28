package io.github.g42l.mathelier.math

import androidx.compose.foundation.Canvas
import androidx.compose.foundation.layout.size
import androidx.compose.material3.MaterialTheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.remember
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.platform.LocalDensity
import androidx.compose.ui.semantics.contentDescription
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.rememberTextMeasurer
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import io.github.g42l.mathelier.core.MathRow

@Composable
fun rememberMathBlock(row: MathRow, fontSize: TextUnit, ink: Color): Block {
    val measurer = rememberTextMeasurer(cacheSize = 64)
    val density = LocalDensity.current
    val colors = MathColors(ink, MaterialTheme.colorScheme.primaryContainer, MaterialTheme.colorScheme.primary)
    return remember(row, fontSize, colors, density, measurer) {
        MathLayout(measurer, density, colors).layout(row, with(density) { fontSize.toPx() })
    }
}

/** A formula that isn't being edited. */
@Composable
fun MathText(
    row: MathRow,
    /** Read aloud by screen readers. */
    description: String,
    modifier: Modifier = Modifier,
    fontSize: TextUnit = 20.sp,
    color: Color = MaterialTheme.colorScheme.onSurface,
) {
    val block = rememberMathBlock(row, fontSize, color)
    val density = LocalDensity.current
    Canvas(
        with(density) { modifier.size(block.width.toDp(), block.height.toDp()) }
            .semantics { contentDescription = description },
    ) {
        block.draw(this, 0f, block.ascent)
    }
}
