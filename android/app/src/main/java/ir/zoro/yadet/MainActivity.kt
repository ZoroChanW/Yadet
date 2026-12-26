package ir.zoro.yadet

import android.Manifest
import android.content.Intent
import android.os.Build
import android.os.Bundle
import android.provider.Settings
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableIntStateOf
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.setValue
import kotlin.concurrent.thread

class MainActivity : ComponentActivity() {
    /** Bumped to make the screens reload from the core. */
    private var version by mutableIntStateOf(0)

    private val askNotifications =
        registerForActivityResult(ActivityResultContracts.RequestPermission()) { changed() }

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        if (Build.VERSION.SDK_INT >= 33) askNotifications.launch(Manifest.permission.POST_NOTIFICATIONS)
        Reminders.keepAlive(this)
        setContent {
            YadetApp(
                version = version,
                onChanged = ::changed,
                openBattery = {
                    runCatching {
                        startActivity(Intent(Settings.ACTION_IGNORE_BATTERY_OPTIMIZATION_SETTINGS))
                    }
                },
            )
        }
    }

    override fun onResume() {
        super.onResume()
        changed()
        thread {
            if (Reminders.autoSync(applicationContext)) runOnUiThread { changed() }
        }
    }

    private fun changed() {
        version++
        val app = applicationContext
        thread {
            Reminders.check(app)
            Reminders.sendRemote(app)
        }
    }
}
