package io.github.g42l.mathelier.ui

import androidx.compose.foundation.layout.size
import androidx.compose.foundation.text.BasicText
import androidx.compose.foundation.text.TextAutoSize
import androidx.compose.material3.ExperimentalMaterial3Api
import androidx.compose.material3.Icon
import androidx.compose.material3.IconButton
import androidx.compose.material3.LocalContentColor
import androidx.compose.material3.LocalTextStyle
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.PlainTooltip
import androidx.compose.material3.Text
import androidx.compose.material3.TooltipBox
import androidx.compose.material3.TooltipDefaults
import androidx.compose.material3.rememberTooltipState
import androidx.compose.runtime.Composable
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.graphics.StrokeCap
import androidx.compose.ui.graphics.StrokeJoin
import androidx.compose.ui.graphics.vector.ImageVector
import androidx.compose.ui.graphics.vector.addPathNodes
import androidx.compose.ui.semantics.heading
import androidx.compose.ui.semantics.semantics
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.style.TextAlign
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp

/** Line icons on a 24 by 24 grid. */
object MathelierIcons {
    private fun icon(name: String, path: String, filled: Boolean = false): ImageVector =
        ImageVector.Builder(name, 24.dp, 24.dp, 24f, 24f).addPath(
            pathData = addPathNodes(path),
            fill = if (filled) SolidColor(Color.Black) else null,
            stroke = SolidColor(Color.Black),
            strokeLineWidth = 1.9f,
            strokeLineCap = StrokeCap.Round,
            strokeLineJoin = StrokeJoin.Round,
        ).build()

    val Undo = icon("Undo", "M8 4.5L4 8.5L8 12.5M4 8.5H14A5.5 5.5 0 0 1 14 19.5H8")
    val Redo = icon("Redo", "M16 4.5L20 8.5L16 12.5M20 8.5H10A5.5 5.5 0 0 0 10 19.5H16")
    val Share = icon("Share", "M17.5 8.5A2.8 2.8 0 1 0 17.5 2.9A2.8 2.8 0 1 0 17.5 8.5M6.5 14.8A2.8 2.8 0 1 0 6.5 9.2A2.8 2.8 0 1 0 6.5 14.8M17.5 21.1A2.8 2.8 0 1 0 17.5 15.5A2.8 2.8 0 1 0 17.5 21.1M9 10.7L15 7.1M9 13.3L15 16.9")
    val Copy = icon("Copy", "M9 9H19V20H9ZM15 9V4H5V15H9")
    val Cut = icon("Cut", "M8.2 15.8L18 4M15.8 15.8L6 4M8.5 18A2.5 2.5 0 1 1 3.5 18A2.5 2.5 0 1 1 8.5 18M20.5 18A2.5 2.5 0 1 1 15.5 18A2.5 2.5 0 1 1 20.5 18")
    val Paste = icon("Paste", "M9 5H6V20H18V5H15M9 3.5H15V7H9ZM9.5 11.5H14.5M9.5 15.5H14.5")
    val Delete = icon("Delete", "M4 7H20M9 7V4H15V7M6 7L7 20H17L18 7M10 11V16M14 11V16")
    val Close = icon("Close", "M7 7L17 17M17 7L7 17")
    val Left = icon("Left", "M14.5 5.5L8 12L14.5 18.5")
    val Right = icon("Right", "M9.5 5.5L16 12L9.5 18.5")
    val Up = icon("Up", "M5.5 14.5L12 8L18.5 14.5")
    val Down = icon("Down", "M5.5 9.5L12 16L18.5 9.5")
    val Backspace = icon("Backspace", "M9 5H21V19H9L3 12ZM12.5 9.5L17.5 14.5M17.5 9.5L12.5 14.5")
    val Keyboard = icon(
        "Keyboard",
        "M3 6H21V18H3ZM7 10H7.01M10.5 10H10.51M14 10H14.01M17.5 10H17.51M8 14.2H16",
    )
    val HideKeyboard = icon(
        "HideKeyboard",
        "M3 4H21V15H3ZM7 7.8H7.01M10.5 7.8H10.51M14 7.8H14.01M17.5 7.8H17.51M8 11.5H16M9 18.5L12 21.2L15 18.5",
    )
    val Enter = icon("Enter", "M20 5V13H4.5M9 8.5L4.5 13L9 17.5")
    val Stop = icon("Stop", "M7 7H17V17H7Z", filled = true)
    val Plot = icon("Plot", "M4 4V20H20M7.5 15.5C10.5 15.5 10.5 8.5 13.5 8.5C16 8.5 15.5 12 19.5 6")
    val Steps = icon("Steps", "M3.5 19.5H8.5V14.5H13.5V9.5H18.5V4.5H21")
    val Cube = icon("Cube", "M12 3L20 7.5V16.5L12 21L4 16.5V7.5ZM4 7.5L12 12L20 7.5M12 12V21")
    val Move = icon(
        "Move",
        "M12 3V21M3 12H21M9.5 5.5L12 3L14.5 5.5M9.5 18.5L12 21L14.5 18.5M5.5 9.5L3 12L5.5 14.5M18.5 9.5L21 12L18.5 14.5",
    )
    val Point = icon("Point", "M12 9A3 3 0 1 0 12 15A3 3 0 1 0 12 9Z", filled = true)
    val Segment = icon(
        "Segment",
        "M5 17A2 2 0 1 0 5 21A2 2 0 1 0 5 17ZM19 3A2 2 0 1 0 19 7A2 2 0 1 0 19 3ZM6.5 17.5L17.5 6.5",
    )
    val Line = icon(
        "Line",
        "M3 21L21 3M8.5 13.5A2 2 0 1 0 8.5 17.5A2 2 0 1 0 8.5 13.5ZM15.5 6.5A2 2 0 1 0 15.5 10.5A2 2 0 1 0 15.5 6.5Z",
    )
    val Circle = icon("Circle", "M12 3.5A8.5 8.5 0 1 0 12 20.5A8.5 8.5 0 1 0 12 3.5ZM12 12H12.01")
    val Polygon = icon("Polygon", "M12 3.5L20.5 10L17 20H7L3.5 10Z")
    val Midpoint = icon("Midpoint", "M3 12H8.5M15.5 12H21M3 8.5V15.5M21 8.5V15.5M12 9A3 3 0 1 0 12 15A3 3 0 1 0 12 9Z")
    val Perpendicular = icon("Perpendicular", "M12 3.5V19.5M3.5 19.5H20.5M12 15H16.5V19.5")
    val Parallel = icon("Parallel", "M4 19.5L12 4.5M12 19.5L20 4.5")
    val Bisector = icon("Bisector", "M4 12H20M12 3V6M12 9V15M12 18V21M7.5 10V14M16.5 10V14")
    val Measure = icon("Measure", "M3 15.5L15.5 3L21 8.5L8.5 21ZM6.5 12L8.5 14M9.8 8.8L12.6 11.6M13 5.5L15 7.5")
    val Angle = icon("Angle", "M20.5 19.5H3.5L14.5 4.5M11 19.5A7.5 7.5 0 0 0 8 13.5")
    val Reflect = icon("Reflect", "M12 3V6M12 9V15M12 18V21M8.5 7V17H3ZM15.5 7V17H21Z")
    val Rotate = icon("Rotate", "M19.5 12A7.5 7.5 0 1 1 15.8 5.5M12.5 7.5L16.2 5.8L14.5 2M12 11.2A0.8 0.8 0 1 0 12 12.8A0.8 0.8 0 1 0 12 11.2Z")
    val Translate = icon("Translate", "M6.5 17.5L20 4M12.5 4H20V11.5M5 17A2 2 0 1 0 5 21A2 2 0 1 0 5 17Z")
    val Scale = icon("Scale", "M4 13.5H10.5V20H4ZM4 10V4H20V20H14M12.5 11.5L16.5 7.5M12.5 7.5H16.5V11.5")
    val Locus = icon("Locus", "M3 19C4 5 9 4 12 12C15 20 20 19 21 5M12 9.5A2.5 2.5 0 1 0 12 14.5A2.5 2.5 0 1 0 12 9.5Z")
    val Calculator = icon("Calculator", "M5.5 3H18.5V21H5.5ZM8.5 6.5H15.5V9.5H8.5ZM9 13H9.01M12 13H12.01M15 13H15.01M9 17H9.01M12 17H12.01M15 17H15.01")
    val Table = icon("Table", "M3.5 4.5H20.5V19.5H3.5ZM3.5 9.5H20.5M3.5 14.5H20.5M9.5 4.5V19.5")
    val Code = icon("Code", "M8 7L3 12L8 17M16 7L21 12L16 17M13.5 5L10.5 19")
    val Console = icon("Console", "M3 4.5H21V19.5H3ZM6.5 9L9.5 12L6.5 15M12 15.5H17")
    val Run = icon("Run", "M7 4.5L19 12L7 19.5Z", filled = true)
    val Indent = icon("Indent", "M4 5H20M11 10H20M11 14H20M4 19H20M4 9L7.5 12L4 15")
    val Add = icon("Add", "M12 5V19M5 12H19")
    val Edit = icon("Edit", "M4 20L5 15.5L16 4.5L19.5 8L8.5 19ZM13.5 7L17 10.5")
    val Check = icon("Check", "M5 12.5L10 17.5L19.5 7")
    val Settings = icon("Settings", "M3 7H12M17 7H21M3 17H7M12 17H21M14.5 4.5A2.5 2.5 0 1 0 14.5 9.5A2.5 2.5 0 1 0 14.5 4.5M9.5 14.5A2.5 2.5 0 1 0 9.5 19.5A2.5 2.5 0 1 0 9.5 14.5")
    val Save = icon("Save", "M12 4V15M7.5 10.5L12 15L16.5 10.5M4 16V20H20V16")
    val Open = icon("Open", "M3 19.5V5H9.5L11.5 7.5H20V11M3 19.5L6 11H22L19 19.5Z")
    val Text = icon("Text", "M6 3.5H18V20.5H6ZM9 8H15M9 12H15M9 16H13")
    val AddNote = icon("AddNote", "M12.5 4H5V20H19V11.5M8.5 12H13M8.5 16H15.5M18 2.5V8.5M15 5.5H21")
    val Flatter = icon("Flatter", "M5 12H19M12 2.5V8.5M9 5.5L12 8.5L15 5.5M12 21.5V15.5M9 18.5L12 15.5L15 18.5")
    val Again = icon("Again", "M19.5 12A7.5 7.5 0 1 1 16.8 6.3M17.2 2.5V6.6H13")
    val Letter = icon("Letter", "M5 7V4.5H19V7M12 4.5V19.5M9.5 19.5H14.5")
    val Heading = icon("Heading", "M6.5 4.5V19.5M17.5 4.5V19.5M6.5 12H17.5")
    val Formula = icon("Formula", "M3 13H5.5L9 19.5L12.5 4.5H21M14.5 10.5L20 17.5M20 10.5L14.5 17.5")
    val Mail = icon("Mail", "M3 6H21V18H3ZM3 6.5L12 13L21 6.5")
    val Money = icon("Money", "M3 7H21V17H3ZM12 9.5A2.5 2.5 0 1 0 12 14.5A2.5 2.5 0 1 0 12 9.5M6 12H6.01M18 12H18.01")
    val Bars = icon("Bars", "M4 20H20M7.5 16V12M12 16V5M16.5 16V9")
    val FitHeight = icon("FitHeight", "M5 3.5H19M5 20.5H19M12 7V17M9 10L12 7L15 10M9 14L12 17L15 14")
    val Recenter = icon(
        "Recenter",
        "M12 3V6.5M12 17.5V21M3 12H6.5M17.5 12H21M12 8.5A3.5 3.5 0 1 0 12 15.5A3.5 3.5 0 1 0 12 8.5",
    )
    val Shield = icon("Shield", "M12 3L19.5 6V11.5C19.5 16 16.5 19.5 12 21C7.5 19.5 4.5 16 4.5 11.5V6ZM8.5 12L11 14.5L15.5 9.5")
    val AddRow = icon("AddRow", "M4 4H20V10H4ZM12 4V10M12 13.5V20.5M8.5 17H15.5")
    val RemoveRow = icon("RemoveRow", "M4 4H20V10H4ZM12 4V10M8.5 17H15.5")
    val AddColumn = icon("AddColumn", "M4 4H10V20H4ZM4 12H10M17 8.5V15.5M13.5 12H20.5")
    val RemoveColumn = icon("RemoveColumn", "M4 4H10V20H4ZM4 12H10M13.5 12H20.5")
    private const val EYE =
        "M2.5 12C6 5.8 18 5.8 21.5 12C18 18.2 6 18.2 2.5 12ZM12 9.4A2.6 2.6 0 1 0 12 14.6A2.6 2.6 0 1 0 12 9.4"
    val Shown = icon("Shown", EYE)
    val Hidden = icon("Hidden", EYE + "M4.5 3.5L19.5 20.5")
    val Back = icon("Back", "M20 12H4.5M10.5 6L4.5 12L10.5 18")
    val Next = icon("Next", "M12 4V19.5M6 13.5L12 19.5L18 13.5")
}

/** The name of a page. Screen readers jump from one to the next. */
@Composable
fun Title(text: String, modifier: Modifier = Modifier) = Text(text, modifier.semantics { heading() }, style = MaterialTheme.typography.titleLarge)

/** One line that gets smaller rather than being cut off. */
@Composable
fun FittingText(text: String, size: TextUnit, color: Color, modifier: Modifier = Modifier, weight: FontWeight? = null) {
    BasicText(
        text,
        modifier,
        style = LocalTextStyle.current.copy(
            color = color,
            textAlign = TextAlign.Center,
            fontWeight = weight,
            // Otherwise the empty space above and below has to fit as well.
            lineHeight = TextUnit.Unspecified,
        ),
        maxLines = 1,
        softWrap = false,
        autoSize = TextAutoSize.StepBased(minFontSize = 4.sp, maxFontSize = size, stepSize = 0.5.sp),
    )
}

/** An icon button. Its name is read aloud, and shown when it is held. */
@OptIn(ExperimentalMaterial3Api::class)
@Composable
fun IconAction(
    icon: ImageVector,
    name: String,
    onClick: () -> Unit,
    modifier: Modifier = Modifier,
    enabled: Boolean = true,
    tint: Color? = null,
) {
    Named(name, modifier) {
        IconButton(onClick = onClick, enabled = enabled) {
            Icon(icon, name, tint = tint ?: LocalContentColor.current)
        }
    }
}

/** Shows [name] when [content] is held. */
@OptIn(ExperimentalMaterial3Api::class)
@Suppress("DEPRECATION") // The successor is not in this version of the library yet.
@Composable
fun Named(name: String, modifier: Modifier = Modifier, content: @Composable () -> Unit) {
    TooltipBox(
        positionProvider = TooltipDefaults.rememberPlainTooltipPositionProvider(),
        tooltip = { PlainTooltip { Text(name) } },
        state = rememberTooltipState(),
        modifier = modifier,
        content = content,
    )
}

@Composable
fun SmallIcon(icon: ImageVector, name: String?) = Icon(icon, name, Modifier.size(20.dp))
