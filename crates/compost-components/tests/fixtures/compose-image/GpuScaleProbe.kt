import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.size
import androidx.compose.ui.InternalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asComposeCanvas
import androidx.compose.ui.graphics.toComposeImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.scene.CanvasLayersComposeScene
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import androidx.compose.ui.unit.dp
import com.sun.jna.Library
import com.sun.jna.Native
import java.awt.image.BufferedImage
import java.io.File
import javax.imageio.ImageIO
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.DirectContext
import org.jetbrains.skia.Image as SkiaImage
import org.jetbrains.skia.ImageInfo
import org.jetbrains.skia.Surface

private interface ReferenceDevice : Library {
    fun openDevice(): Int
    fun gpuAdapter(): Long
    fun gpuDevice(): Long
    fun gpuQueue(): Long
}

@OptIn(InternalComposeUiApi::class)
fun main(args: Array<String>) {
    val directory = File(args[0])
    val native = Native.load(File(args[1]).absolutePath, ReferenceDevice::class.java)
    check(native.openDevice() == 0)
    val context = DirectContext.makeDirect3D(native.gpuAdapter(), native.gpuDevice(), native.gpuQueue())
    val source = File(directory, "stripes.png")
    val bitmap = BufferedImage(4, 2, BufferedImage.TYPE_INT_ARGB)
    val stripes = intArrayOf(0xffff0000.toInt(), 0xff00ff00.toInt(), 0xff00ff00.toInt(), 0xff0000ff.toInt())
    for (x in stripes.indices) for (y in 0..1) bitmap.setRGB(x, y, stripes[x])
    ImageIO.write(bitmap, "png", source)
    val image = bitmap.toComposeImageBitmap()
    val decoded = SkiaImage.makeFromEncoded(source.readBytes()).toComposeImageBitmap()
    val swatch = BufferedImage(7, 5, BufferedImage.TYPE_INT_ARGB)
    for (x in 0 until swatch.width) for (y in 0 until swatch.height) {
        val r = (31 * x + 47 * y) % 256
        val g = (99 * x + 13 * y) % 256
        val b = (17 * x + 61 * y) % 256
        swatch.setRGB(x, y, 0xff000000.toInt() or (r shl 16) or (g shl 8) or b)
    }
    val swatchFile = File(directory, "swatch.png")
    ImageIO.write(swatch, "png", swatchFile)
    val swatchImage = SkiaImage.makeFromEncoded(swatchFile.readBytes()).toComposeImageBitmap()
    context.use {
        for (extent in listOf(16, 24)) for ((name, scale) in listOf(
            "fit" to ContentScale.Fit, "crop" to ContentScale.Crop,
            "fill" to ContentScale.FillBounds, "decoded" to ContentScale.FillBounds,
            "swatch" to ContentScale.FillBounds,
        )) {
            val info = ImageInfo.makeN32Premul(extent, extent)
            val scene = CanvasLayersComposeScene(density = Density(extent / 16f), size = IntSize(extent, extent))
            try {
                scene.setContent {
                    Box(Modifier.fillMaxSize().background(Color.Black)) {
                        val painter = when (name) {
                            "swatch" -> swatchImage
                            "decoded" -> decoded
                            else -> image
                        }
                        Image(painter, null, Modifier.size(16.dp), contentScale = scale)
                    }
                }
                Surface.makeRenderTarget(context, false, info).use { surface ->
                    scene.render(surface.canvas.asComposeCanvas(), 0)
                    Bitmap().use { pixels ->
                        check(pixels.allocPixels(info))
                        check(surface.readPixels(pixels, 0, 0))
                        SkiaImage.makeFromBitmap(pixels).use { snapshot ->
                            snapshot.encodeToData()!!.use { File(directory, "kotlin-gpu-$name-$extent.png").writeBytes(it.bytes) }
                        }
                    }
                }
            } finally {
                scene.close()
            }
        }
    }
    java.lang.ref.Reference.reachabilityFence(native)
}
