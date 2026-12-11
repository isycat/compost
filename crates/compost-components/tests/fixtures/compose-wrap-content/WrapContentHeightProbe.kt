import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.offset
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.wrapContentHeight
import androidx.compose.ui.Alignment
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.draw.clipToBounds
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.unit.Density
import androidx.compose.ui.unit.dp
import java.io.File

@Suppress("DEPRECATION")
fun main(args: Array<String>) {
    val output = File(args[0])
    for (density in listOf(1f, 1.5f)) {
        val scene = ImageComposeScene((96 * density).toInt(), (68 * density).toInt(), Density(density)) {
            Box(Modifier.fillMaxSize().background(Color.Black)) {
                Box(Modifier.size(80.dp, 44.dp).clipToBounds(), contentAlignment = Alignment.Center) {
                    Column(
                        Modifier.wrapContentHeight(Alignment.CenterVertically, unbounded = true)
                            .offset(y = (-2).dp),
                        verticalArrangement = Arrangement.spacedBy(4.dp),
                    ) {
                        for (color in listOf(Color.Red, Color.Green, Color.Blue)) {
                            Box(Modifier.fillMaxWidth().height(22.dp).background(color))
                        }
                    }
                }
            }
        }
        try {
            scene.render(0).use { image ->
                image.encodeToData()!!.use { data ->
                    File(output, "wrap-content-height-${(density * 100).toInt()}.png").writeBytes(data.bytes)
                }
            }
        } finally {
            scene.close()
        }
    }
}
