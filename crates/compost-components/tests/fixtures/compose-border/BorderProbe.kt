import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.layout.*
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.Dp
import androidx.compose.ui.unit.dp
import java.io.File

@Suppress("DEPRECATION")
fun main(args: Array<String>) {
    for (density in listOf(1f, 1.5f)) for (width in listOf(Dp.Hairline, 1.dp, 1.5.dp)) {
        val size = (16 * density).toInt()
        val scene = ImageComposeScene(size, size, Density(density)) {
            Box(Modifier.fillMaxSize().background(Color.Black).border(width, Color.White))
        }
        try {
            scene.render(0).use { frame -> frame.encodeToData()!!.use { File(args[0], "kotlin-border-${width.value}-$size.png").writeBytes(it.bytes) } }
        } finally { scene.close() }
    }
}
