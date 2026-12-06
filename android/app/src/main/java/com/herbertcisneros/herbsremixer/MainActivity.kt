package com.herbertcisneros.herbsremixer

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.enableEdgeToEdge
import com.herbertcisneros.herbsremixer.nav.RemixerApp
import com.herbertcisneros.herbsremixer.theme.RemixerTheme

/** The one window: the theme (light and dark follow the phone) around the app's navigation. */
class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        enableEdgeToEdge()
        setContent { RemixerTheme { RemixerApp() } }
    }
}
