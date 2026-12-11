import androidx.compose.foundation.layout.Column
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Text
import androidx.compose.runtime.mutableStateOf
import androidx.compose.ui.ImageComposeScene
import androidx.compose.ui.Modifier
import androidx.compose.ui.focus.FocusRequester
import androidx.compose.ui.focus.focusRequester
import androidx.compose.ui.layout.onSizeChanged
import androidx.compose.ui.unit.Density
import kotlinx.coroutines.runBlocking

@Suppress("DEPRECATION")
fun main() = runBlocking {
    for (density in listOf(1f, 1.25f, 1.5f, 2f)) {
        val focus = FocusRequester()
        val query = mutableStateOf("")
        var height = 0
        val scene = ImageComposeScene(700, 300, Density(density), coroutineContext = coroutineContext) {
            MaterialTheme {
                Column {
                    OutlinedTextField(
                        value = query.value,
                        onValueChange = { query.value = it },
                        modifier = Modifier.focusRequester(focus).onSizeChanged { height = it.height },
                        placeholder = { Text("Search heroes...") },
                        singleLine = true,
                    )
                }
            }
        }
        try {
            var frame = 0L
            fun measure(): Int {
                repeat(4) { scene.render(frame++ * 16_666_667L).close() }
                return height
            }
            val resting = measure()
            focus.requestFocus()
            val editing = measure()
            query.value = "Drow"
            println("$density $resting $editing ${measure()}")
        } finally {
            scene.close()
        }
    }
}
