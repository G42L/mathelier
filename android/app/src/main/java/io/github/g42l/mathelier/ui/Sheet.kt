package io.github.g42l.mathelier.ui

import android.content.Context
import android.content.Intent
import android.graphics.Bitmap
import android.graphics.pdf.PdfDocument
import androidx.compose.foundation.layout.Box
import androidx.compose.material3.DropdownMenu
import androidx.compose.material3.DropdownMenuItem
import androidx.compose.material3.Text
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.setValue
import androidx.compose.ui.geometry.CornerRadius
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Canvas
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.ImageBitmap
import androidx.compose.ui.graphics.asImageBitmap
import androidx.compose.ui.graphics.drawscope.CanvasDrawScope
import androidx.compose.ui.graphics.drawscope.DrawScope
import androidx.compose.ui.graphics.drawscope.Stroke
import androidx.compose.ui.graphics.drawscope.clipRect
import androidx.compose.ui.graphics.drawscope.inset
import androidx.compose.ui.graphics.drawscope.scale
import androidx.compose.ui.graphics.toArgb
import androidx.compose.ui.text.TextMeasurer
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.drawText
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.font.createFontFamilyResolver
import androidx.compose.ui.unit.Constraints
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.LayoutDirection
import androidx.compose.ui.unit.TextUnit
import androidx.compose.ui.unit.sp
import androidx.core.content.FileProvider
import io.github.g42l.mathelier.core.MathRow
import io.github.g42l.mathelier.core.Plot
import io.github.g42l.mathelier.core.Worked
import io.github.g42l.mathelier.core.tr
import io.github.g42l.mathelier.math.MathColors
import io.github.g42l.mathelier.math.MathLayout
import java.io.File
import kotlin.math.ceil
import kotlin.math.min

/** Offers a picture or a PDF. */
@Composable
internal fun ShareButton(onShare: (asPdf: Boolean) -> Unit) {
    var open by remember { mutableStateOf(false) }
    Box {
        IconAction(MathelierIcons.Share, tr("Share"), onClick = { open = true })
        DropdownMenu(open, { open = false }) {
            for ((name, asPdf) in listOf(tr("As a picture") to false, tr("As a PDF") to true)) {
                DropdownMenuItem(text = { Text(name) }, onClick = {
                    open = false
                    onShare(asPdf)
                })
            }
        }
    }
}

/** Only the last file stays, in a folder that Android may empty. */
internal fun sharedFile(context: Context, asPdf: Boolean): File {
    val folder = File(context.cacheDir, "shared")
    folder.deleteRecursively()
    folder.mkdirs()
    return File(folder, if (asPdf) "Mathelier.pdf" else "Mathelier.png")
}

internal fun sending(context: Context, file: File, asPdf: Boolean): Intent {
    val uri = FileProvider.getUriForFile(context, "${context.packageName}.shared", file)
    val send = Intent(Intent.ACTION_SEND)
        .setType(if (asPdf) "application/pdf" else "image/png")
        .putExtra(Intent.EXTRA_STREAM, uri)
        .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION)
    // For the preview, and for the right to read.
    send.clipData = android.content.ClipData.newRawUri(null, uri)
    return Intent.createChooser(send, null).addFlags(Intent.FLAG_ACTIVITY_NEW_TASK or Intent.FLAG_GRANT_READ_URI_PERMISSION)
}

/** A4 in points of 1/72 inch. */
private const val WIDTH = 595
private const val HEIGHT = 842
private const val MARGIN = 48

/** Pixels in a point: also for text in a PDF, whose letters have whole positions. */
private const val FINE = 4f

/** Higher pictures become coarser instead. */
private const val MAX_PIXELS = 12_000f

/**
 * Text and formulas below each other, for paper rather than for the screen:
 * always the same size, whatever the phone and its settings.
 */
internal class Sheet(context: Context) {
    /** All sizes are in fine pixels. Nothing in a piece is split by a page. */
    private class Piece(val height: Float, val draw: DrawScope.(top: Float) -> Unit)

    private val density = Density(FINE)
    private val measurer = TextMeasurer(createFontFamilyResolver(context), density, LayoutDirection.Ltr, 0)
    private val pieces = mutableListOf<Piece>()
    private val left = MARGIN * FINE
    private val room = (WIDTH - 2 * MARGIN) * FINE

    fun space(points: Int) {
        pieces += Piece(points * FINE) {}
    }

    fun text(text: String, size: TextUnit = 11.5.sp, color: Color = Color(0xFF3E444B), bold: Boolean = false, indent: Int = 0, mark: String? = null, markIndent: Int = 0) {
        val style = TextStyle(color = color, fontSize = size, fontWeight = if (bold) FontWeight.Bold else null)
        val start = left + indent * FINE
        val result = measurer.measure(text, style, constraints = Constraints(maxWidth = (room - indent * FINE).toInt()))
        val number = mark?.let { measurer.measure(it, style.copy(fontWeight = FontWeight.Bold)) }
        pieces += Piece(result.size.height.toFloat()) { top ->
            number?.let { drawText(it, topLeft = Offset(left + markIndent * FINE, top)) }
            drawText(result, topLeft = Offset(start, top))
        }
    }

    /** Too long ones become smaller. */
    fun formula(row: MathRow, size: Float = 15f, color: Color = Color(0xFF1B1F24), indent: Int = 0, dot: Color? = null, more: String? = null, mark: String? = null) {
        val block = MathLayout(measurer, density, MathColors(color, Color.Transparent, Color.Transparent)).layout(row, size * FINE)
        val beside = more?.let { measurer.measure(it, TextStyle(color = color, fontSize = 11.5.sp)) }
        val sign = mark?.let { measurer.measure(it, TextStyle(color = color, fontSize = (size * 0.9f).sp)) }
        val gap = if (beside == null) 0f else 10 * FINE
        val start = left + indent * FINE
        val factor = min(1f, (room - indent * FINE) / (block.width + gap + (beside?.size?.width ?: 0)))
        pieces += Piece(block.height * factor) { top ->
            sign?.let { drawText(it, topLeft = Offset(left, top + block.ascent * factor - it.firstBaseline)) }
            dot?.let { drawCircle(it, 4 * FINE, Offset(left + 4 * FINE, top + block.height * factor / 2)) }
            scale(factor, factor, pivot = Offset(start, top)) {
                block.draw(this, start, top + block.ascent)
                beside?.let { drawText(it, topLeft = Offset(start + block.width + gap, top + block.ascent - it.firstBaseline)) }
            }
        }
    }

    /** What [draw] fills a space with, whose height is [ratio] for a width of 1. */
    fun drawing(ratio: Double, draw: DrawScope.(TextMeasurer) -> Unit) {
        val size = drawingSize(ratio)
        val (width, height) = size.width.toFloat() to size.height.toFloat()
        pieces += Piece(height) { top ->
            inset(left, top, this.size.width - left - width, this.size.height - top - height) {
                clipRect { draw(measurer) }
                drawRect(Color(0xFFDDD7C6), style = Stroke(FINE))
            }
        }
    }

    /** In fine pixels. About as large as on a phone, so that text on it has a usual size. */
    fun drawingSize(ratio: Double) = IntSize((400 * FINE).toInt(), (400 * FINE * ratio).toInt())

    fun picture(image: ImageBitmap) {
        val tallest = (HEIGHT - 2 * MARGIN) * FINE * 0.72f
        val factor = min(room / image.width, tallest / image.height)
        val size = IntSize((image.width * factor).toInt(), (image.height * factor).toInt())
        // The PDF can't hold a picture that lives on the graphics chip.
        val soft = image.asSoftware()
        pieces += Piece(size.height.toFloat()) { top ->
            val at = androidx.compose.ui.unit.IntOffset(((WIDTH * FINE - size.width) / 2).toInt(), top.toInt())
            drawImage(soft, dstOffset = at, dstSize = size)
        }
    }

    /** What is added in [inside] gets a coloured background. */
    fun box(color: Color, inside: Sheet.() -> Unit) {
        val before = pieces.size
        inside()
        val parts = pieces.subList(before, pieces.size).toList()
        repeat(parts.size) { pieces.removeAt(pieces.lastIndex) }
        val pad = 10 * FINE
        val height = parts.map { it.height }.sum()
        pieces += Piece(height + 2 * pad) { top ->
            drawRoundRect(color, Offset(left - pad, top), Size(room + 2 * pad, height + 2 * pad), CornerRadius(pad))
            var y = top + pad
            for (part in parts) {
                part.draw(this, y)
                y += part.height
            }
        }
    }

    private fun drawOn(canvas: android.graphics.Canvas, pieces: List<Piece>, factor: Float, height: Float) {
        canvas.scale(factor, factor)
        CanvasDrawScope().draw(density, LayoutDirection.Ltr, Canvas(canvas), Size(WIDTH * FINE, height)) {
            var y = MARGIN * FINE
            for (piece in pieces) {
                piece.draw(this, y)
                y += piece.height
            }
        }
    }

    private fun pages(): List<List<Piece>> {
        val full = (HEIGHT - 2 * MARGIN) * FINE
        val pages = mutableListOf(mutableListOf<Piece>())
        var used = 0f
        for (piece in pieces) {
            if (used + piece.height > full && pages.last().isNotEmpty()) {
                pages += mutableListOf<Piece>()
                used = 0f
            }
            pages.last() += piece
            used += piece.height
        }
        return pages
    }

    fun write(file: File, asPdf: Boolean, paper: Color): File {
        if (asPdf) {
            val document = PdfDocument()
            pages().forEachIndexed { i, page ->
                val sheet = document.startPage(PdfDocument.PageInfo.Builder(WIDTH, HEIGHT, i + 1).create())
                sheet.canvas.drawColor(paper.toArgb())
                drawOn(sheet.canvas, page, 1 / FINE, HEIGHT * FINE)
                document.finishPage(sheet)
            }
            file.outputStream().use(document::writeTo)
            document.close()
        } else {
            val height = pieces.map { it.height }.sum() + 2 * MARGIN * FINE
            val factor = min(0.5f, MAX_PIXELS / height)
            val bitmap = Bitmap.createBitmap((WIDTH * FINE * factor).toInt(), ceil(height * factor).toInt(), Bitmap.Config.ARGB_8888)
            val canvas = android.graphics.Canvas(bitmap)
            canvas.drawColor(paper.toArgb())
            drawOn(canvas, pieces, factor, height)
            file.outputStream().use { bitmap.compress(Bitmap.CompressFormat.PNG, 100, it) }
            bitmap.recycle()
        }
        return file
    }
}

private fun ImageBitmap.asSoftware(): ImageBitmap {
    val pixels = IntArray(width * height)
    readPixels(pixels)
    return Bitmap.createBitmap(pixels, width, height, Bitmap.Config.ARGB_8888).asImageBitmap()
}

/** Numbered, each [gap] points below the one before. */
internal fun Sheet.steps(model: AppViewModel, worked: Worked, gap: Int, size: Float, indent: Int) {
    worked.steps.forEachIndexed { i, step ->
        space(gap)
        text(step.text, indent = indent + 26, mark = "${i + 1}.", markIndent = indent)
        for (line in step.lines) {
            space(gap / 2)
            formula(model.formula(line), size, indent = indent + 26)
        }
    }
}

internal fun Sheet.stepsSheet(model: AppViewModel, worked: Worked) {
    text(tr("Step by step"), 17.sp, Color(0xFF16304A), bold = true)
    space(14)
    formula(model.formula(worked.equation), 18f)
    steps(model, worked, 16, 15f, 0)
    space(20)
    box(Color(0xFFF9DD9C)) {
        text(worked.conclusion, 13.sp, Color(0xFF16304A), bold = true)
        for ((exact, approx) in worked.answers) {
            space(6)
            formula(model.formula(exact), 17f, more = approx?.let { "≈ ${it.replace('-', '−').replace("*", "")}" })
        }
    }
    space(18)
    text("Mathelier", 9.sp, Color(0xFF8A8778))
}

/** The graph as it is on the screen, with its formulas below. */
internal fun Sheet.graphSheet(model: AppViewModel, picture: ImageBitmap, plots: List<Plot>, colors: List<Color>, ink: Color) {
    picture(picture)
    for (plot in plots) {
        space(9)
        formula(model.formula(plot.shown), 14f, ink, indent = 18, dot = colors[plot.color % colors.size])
    }
    val sliders = if (model.solid) model.document.surfaceSliders else model.document.sliders
    if (sliders.isNotEmpty()) {
        space(9)
        text(sliders.joinToString("    ") { "${it.name} = ${it.label.replace('-', '−')}" }, color = ink, indent = 18)
    }
    if (!model.solid) {
        model.area?.size?.let {
            space(9)
            text(tr("Area = {0}", it.replace('-', '−')), color = ink, indent = 18)
        }
        model.tangent?.let {
            space(9)
            text(tr("Tangent") + ": y = " + it.text.replace('-', '−').replace("*", ""), color = ink, indent = 18)
        }
    }
    space(14)
    text("Mathelier", 9.sp, Color(0xFF8A8778))
}
