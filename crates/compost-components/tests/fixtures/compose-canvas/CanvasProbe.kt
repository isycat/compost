import androidx.compose.foundation.Canvas
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.ui.InternalComposeUiApi
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.alpha
import androidx.compose.ui.geometry.Offset
import androidx.compose.ui.geometry.Size
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.asComposeCanvas
import androidx.compose.ui.graphics.drawscope.rotate
import androidx.compose.ui.scene.CanvasLayersComposeScene
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.IntSize
import com.sun.jna.Library
import com.sun.jna.Native
import java.io.File
import org.jetbrains.skia.Bitmap
import org.jetbrains.skia.DirectContext
import org.jetbrains.skia.Image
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
    val native = Native.load(File(args[1]).absolutePath, ReferenceDevice::class.java)
    check(native.openDevice() == 0)
    DirectContext.makeDirect3D(native.gpuAdapter(), native.gpuDevice(), native.gpuQueue()).use { gpu ->
        for (extent in listOf(16, 24)) {
            val scene = CanvasLayersComposeScene(density = Density(extent / 16f), size = IntSize(extent, extent))
            scene.setContent {
                Box(Modifier.fillMaxSize().background(Color.Black)) {
                    Canvas(Modifier.fillMaxSize()) {
                        drawRect(Color.Blue, Offset(size.width / 2, 0f), Size(size.width / 2, size.height))
                    }
                    Canvas(Modifier.fillMaxSize().alpha(0.5f)) {
                        val u = size.width / 8
                        rotate(90f) {
                            drawRect(Color.White, Offset(u, u), Size(4*u, 4*u))
                            drawRect(Color.Red, Offset(3*u, 3*u), Size(4*u, 4*u))
                        }
                    }
                }
            }
            try {
                val info = ImageInfo.makeN32Premul(extent, extent)
                Surface.makeRenderTarget(gpu, false, info).use { surface ->
                    scene.render(surface.canvas.asComposeCanvas(), 0)
                    scene.render(surface.canvas.asComposeCanvas(), 16_666_667)
                    Bitmap().use { pixels ->
                        check(pixels.allocPixels(info) && surface.readPixels(pixels, 0, 0))
                        Image.makeFromBitmap(pixels).use { image ->
                            image.encodeToData()!!.use { File(args[0], "kotlin-canvas-$extent.png").writeBytes(it.bytes) }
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
