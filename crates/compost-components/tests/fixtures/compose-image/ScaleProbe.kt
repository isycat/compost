import androidx.compose.foundation.Image
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.*
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.toComposeImageBitmap
import androidx.compose.ui.layout.ContentScale
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import java.awt.image.BufferedImage
import java.io.File

@Suppress("DEPRECATION")
fun main(args: Array<String>) {
    val bitmap = BufferedImage(4, 2, BufferedImage.TYPE_INT_ARGB)
    val stripes = intArrayOf(0xffff0000.toInt(), 0xff00ff00.toInt(), 0xff00ff00.toInt(), 0xff0000ff.toInt())
    for (x in 0..3) for (y in 0..1) bitmap.setRGB(x, y, stripes[x])
    val image = bitmap.toComposeImageBitmap()
    for (scale in listOf(1f, 1.5f)) for (mode in listOf("fit","crop","fill")) {
        val size = (16 * scale).toInt()
        val scene = ImageComposeScene(size, size, Density(scale)) {
            Box(Modifier.fillMaxSize().background(Color.Black)) {
                when(mode) {
                    "fit" -> Image(image, null, Modifier.size(16.dp))
                    "crop" -> Image(image, null, Modifier.size(16.dp), contentScale = ContentScale.Crop)
                    "fill" -> Image(image, null, Modifier.size(16.dp), contentScale = ContentScale.FillBounds)
                }
            }
        }
        try {
            scene.render(0).use { frame -> frame.encodeToData()!!.use { File(args[0], "kotlin-$mode-$size.png").writeBytes(it.bytes) } }
        } finally { scene.close() }
    }
}
