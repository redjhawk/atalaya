package com.jorge.locator

import android.app.Activity
import android.os.Bundle
import android.widget.TextView

/** Placeholder status screen; issue #25 replaces it with the real one. */
class StatusActivity : Activity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContentView(TextView(this).apply { text = getString(R.string.app_name) })
    }
}
