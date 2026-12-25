package com.local.vaultkey

import android.app.Activity
import android.content.Intent
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.GradientDrawable
import android.os.Build
import android.os.Bundle
import android.service.autofill.Dataset
import android.text.Editable
import android.text.InputType
import android.text.TextWatcher
import android.util.TypedValue
import android.view.Gravity
import android.view.View
import android.view.autofill.AutofillId
import android.view.autofill.AutofillManager
import android.view.autofill.AutofillValue
import android.widget.Button
import android.widget.EditText
import android.widget.LinearLayout
import android.widget.RemoteViews
import android.widget.ScrollView
import android.widget.TextView
import org.json.JSONObject
import java.io.File
import kotlin.concurrent.thread

/**
 * Native Android Activity launched by VaultKeyAutofillService.
 * Decrypts vault.vlt via Rust JNI, lets the user pick an entry, and returns
 * EXTRA_AUTHENTICATION_RESULT with AutofillValue credentials directly to Android.
 */
class VaultKeyAutofillActivity : Activity() {

    private data class EntryItem(
        val id: String,
        val title: String,
        val username: String,
        val password: String,
        val url: String,
        val favorite: Boolean
    )

    private var usernameId: AutofillId? = null
    private var passwordId: AutofillId? = null
    private var webDomain: String = ""
    private var callingPackage: String = ""
    private var allEntries: List<EntryItem> = emptyList()

    private val bgColor = Color.parseColor("#0F1419")
    private val surfaceColor = Color.parseColor("#161D26")
    private val borderColor = Color.parseColor("#263241")
    private val textColor = Color.parseColor("#E6EDF3")
    private val mutedColor = Color.parseColor("#8B9BB0")
    private val accentColor = Color.parseColor("#2DD4BF")
    private val accentTextColor = Color.parseColor("#06211D")
    private val dangerColor = Color.parseColor("#F87171")

    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)

        usernameId = getParcelableExtraCompat(VaultKeyAutofillService.EXTRA_USERNAME_ID)
        passwordId = getParcelableExtraCompat(VaultKeyAutofillService.EXTRA_PASSWORD_ID)
        webDomain = intent.getStringExtra(VaultKeyAutofillService.EXTRA_WEB_DOMAIN) ?: ""
        callingPackage = intent.getStringExtra(VaultKeyAutofillService.EXTRA_CALLING_PACKAGE) ?: ""

        setResult(RESULT_CANCELED)

        val vaultFile = resolveVaultFile()
        if (vaultFile == null) {
            showNoVaultScreen()
            return
        }
        showUnlockScreen(vaultFile)
    }

    @Suppress("DEPRECATION")
    private fun getParcelableExtraCompat(key: String): AutofillId? {
        return if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            intent.getParcelableExtra(key, AutofillId::class.java)
        } else {
            intent.getParcelableExtra(key)
        }
    }

    private fun resolveVaultFile(): File? {
        val candidates = listOf(
            File(filesDir, "vault.vlt"),
            File(filesDir.parentFile, "app_data/vault.vlt"),
            File(filesDir.parentFile, "files/vault.vlt")
        )
        return candidates.firstOrNull { it.exists() && it.isFile }
    }

    private fun dp(value: Int): Int {
        return TypedValue.applyDimension(
            TypedValue.COMPLEX_UNIT_DIP,
            value.toFloat(),
            resources.displayMetrics
        ).toInt()
    }

    private fun roundedBg(fill: Int, stroke: Int = Color.TRANSPARENT, radiusDp: Int = 12): GradientDrawable {
        return GradientDrawable().apply {
            setColor(fill)
            cornerRadius = dp(radiusDp).toFloat()
            if (stroke != Color.TRANSPARENT) {
                setStroke(dp(1), stroke)
            }
        }
    }

    private fun showNoVaultScreen() {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(bgColor)
            setPadding(dp(24), dp(48), dp(24), dp(24))
            gravity = Gravity.CENTER
        }
        root.addView(TextView(this).apply {
            text = "VaultKey"
            setTextColor(accentColor)
            textSize = 24f
            typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
        })
        root.addView(TextView(this).apply {
            text = "No encrypted vault found yet. Open VaultKey first to create or import your vault."
            setTextColor(mutedColor)
            textSize = 14f
            gravity = Gravity.CENTER
            setPadding(0, dp(12), 0, dp(24))
        })
        val openBtn = Button(this).apply {
            text = "Open VaultKey"
            setTextColor(accentTextColor)
            background = roundedBg(accentColor, radiusDp = 10)
            setOnClickListener {
                startActivity(Intent(this@VaultKeyAutofillActivity, MainActivity::class.java))
                finish()
            }
        }
        root.addView(openBtn)
        setContentView(root)
    }

    private fun showUnlockScreen(vaultFile: File) {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(bgColor)
            setPadding(dp(24), dp(48), dp(24), dp(24))
            gravity = Gravity.CENTER_HORIZONTAL
        }

        val targetHint = when {
            webDomain.isNotBlank() -> webDomain
            callingPackage.isNotBlank() -> callingPackage.substringAfterLast('.')
            else -> ""
        }

        root.addView(TextView(this).apply {
            text = "VaultKey Autofill"
            setTextColor(accentColor)
            textSize = 22f
            typeface = Typeface.DEFAULT_BOLD
            gravity = Gravity.CENTER
        })

        root.addView(TextView(this).apply {
            text = if (targetHint.isNotBlank()) "Unlock to fill credentials for $targetHint" else "Enter your master password to fill credentials"
            setTextColor(mutedColor)
            textSize = 13.5f
            gravity = Gravity.CENTER
            setPadding(0, dp(6), 0, dp(22))
        })

        val card = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            background = roundedBg(surfaceColor, borderColor, radiusDp = 14)
            setPadding(dp(18), dp(18), dp(18), dp(18))
        }

        val pwInput = EditText(this).apply {
            hint = "Master Password"
            setHintTextColor(mutedColor)
            setTextColor(textColor)
            inputType = InputType.TYPE_CLASS_TEXT or InputType.TYPE_TEXT_VARIATION_PASSWORD
            background = roundedBg(bgColor, borderColor, radiusDp = 10)
            setPadding(dp(14), dp(12), dp(14), dp(12))
        }
        card.addView(pwInput, LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        ))

        val errView = TextView(this).apply {
            setTextColor(dangerColor)
            textSize = 13f
            setPadding(0, dp(8), 0, dp(8))
        }
        card.addView(errView)

        val unlockBtn = Button(this).apply {
            text = "Unlock & Pick Entry"
            isAllCaps = false
            setTextColor(accentTextColor)
            typeface = Typeface.DEFAULT_BOLD
            background = roundedBg(accentColor, radiusDp = 10)
        }
        card.addView(unlockBtn, LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            dp(48)
        ))

        val cancelBtn = Button(this).apply {
            text = "Cancel"
            isAllCaps = false
            setTextColor(mutedColor)
            background = roundedBg(Color.TRANSPARENT, borderColor, radiusDp = 10)
            setOnClickListener { finish() }
        }
        val cancelParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            dp(44)
        ).apply { topMargin = dp(10) }
        card.addView(cancelBtn, cancelParams)

        root.addView(card, LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        ))

        unlockBtn.setOnClickListener {
            val pw = pwInput.text.toString()
            if (pw.isEmpty()) {
                errView.text = "Enter your master password"
                return@setOnClickListener
            }
            errView.text = ""
            unlockBtn.isEnabled = false
            unlockBtn.text = "Decrypting..."

            thread {
                val jsonRaw = try {
                    VaultKeyAutofillBridge.unlockAndListEntries(vaultFile.absolutePath, pw)
                } catch (e: Throwable) {
                    JSONObject().put("ok", false).put("error", e.message ?: "Native bridge error").toString()
                }
                runOnUiThread {
                    unlockBtn.isEnabled = true
                    unlockBtn.text = "Unlock & Pick Entry"
                    handleUnlockResponse(jsonRaw, errView)
                }
            }
        }

        setContentView(root)
    }

    private fun handleUnlockResponse(jsonRaw: String, errView: TextView) {
        try {
            val obj = JSONObject(jsonRaw)
            if (!obj.optBoolean("ok", false)) {
                errView.text = obj.optString("error", "Unlock failed")
                return
            }
            val arr = obj.optJSONArray("entries")
            val items = mutableListOf<EntryItem>()
            if (arr != null) {
                for (i in 0 until arr.length()) {
                    val e = arr.getJSONObject(i)
                    items.add(
                        EntryItem(
                            id = e.optString("id"),
                            title = e.optString("title"),
                            username = e.optString("username"),
                            password = e.optString("password"),
                            url = e.optString("url"),
                            favorite = e.optBoolean("favorite", false)
                        )
                    )
                }
            }
            allEntries = sortMatchingFirst(items)
            showPickerScreen()
        } catch (e: Exception) {
            errView.text = "Failed to parse vault entries: ${e.message}"
        }
    }

    private fun sortMatchingFirst(entries: List<EntryItem>): List<EntryItem> {
        val domainToken = webDomain.lowercase().removePrefix("www.")
        val pkgToken = callingPackage.lowercase().substringAfterLast('.').takeIf { it.length >= 3 } ?: ""
        return entries.sortedByDescending { entry ->
            var score = 0
            val title = entry.title.lowercase()
            val url = entry.url.lowercase()
            if (domainToken.isNotBlank() && (url.contains(domainToken) || domainToken.contains(title))) {
                score += 100
            }
            if (pkgToken.isNotBlank() && (title.contains(pkgToken) || url.contains(pkgToken))) {
                score += 50
            }
            if (entry.favorite) score += 10
            score
        }
    }

    private fun showPickerScreen() {
        val root = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
            setBackgroundColor(bgColor)
            setPadding(dp(16), dp(28), dp(16), dp(16))
        }

        val header = LinearLayout(this).apply {
            orientation = LinearLayout.HORIZONTAL
            gravity = Gravity.CENTER_VERTICAL
            setPadding(0, 0, 0, dp(12))
        }
        header.addView(TextView(this).apply {
            text = "Choose Account"
            setTextColor(textColor)
            textSize = 19f
            typeface = Typeface.DEFAULT_BOLD
        }, LinearLayout.LayoutParams(0, LinearLayout.LayoutParams.WRAP_CONTENT, 1f))

        header.addView(Button(this).apply {
            text = "Close"
            isAllCaps = false
            setTextColor(textColor)
            background = roundedBg(surfaceColor, borderColor, radiusDp = 8)
            setOnClickListener { finish() }
        })
        root.addView(header)

        val searchInput = EditText(this).apply {
            hint = "Search by service, login, or URL..."
            setHintTextColor(mutedColor)
            setTextColor(textColor)
            background = roundedBg(surfaceColor, borderColor, radiusDp = 12)
            setPadding(dp(14), dp(11), dp(14), dp(11))
        }
        val searchParams = LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            LinearLayout.LayoutParams.WRAP_CONTENT
        ).apply { bottomMargin = dp(12) }
        root.addView(searchInput, searchParams)

        val listContainer = LinearLayout(this).apply {
            orientation = LinearLayout.VERTICAL
        }
        val scroll = ScrollView(this).apply {
            addView(listContainer)
        }
        root.addView(scroll, LinearLayout.LayoutParams(
            LinearLayout.LayoutParams.MATCH_PARENT,
            0,
            1f
        ))

        fun renderList(query: String) {
            listContainer.removeAllViews()
            val q = query.trim().lowercase()
            val filtered = if (q.isEmpty()) allEntries else allEntries.filter {
                it.title.lowercase().contains(q) ||
                    it.username.lowercase().contains(q) ||
                    it.url.lowercase().contains(q)
            }
            if (filtered.isEmpty()) {
                listContainer.addView(TextView(this).apply {
                    text = "No matching entries found."
                    setTextColor(mutedColor)
                    gravity = Gravity.CENTER
                    setPadding(0, dp(32), 0, dp(32))
                })
                return
            }
            filtered.forEach { entry ->
                val card = LinearLayout(this).apply {
                    orientation = LinearLayout.VERTICAL
                    background = roundedBg(surfaceColor, borderColor, radiusDp = 12)
                    setPadding(dp(14), dp(12), dp(14), dp(12))
                    isClickable = true
                    isFocusable = true
                    setOnClickListener { returnCredentials(entry) }
                }
                card.addView(TextView(this).apply {
                    text = (if (entry.favorite) "★ " else "") + entry.title
                    setTextColor(textColor)
                    textSize = 15.5f
                    typeface = Typeface.DEFAULT_BOLD
                })
                if (entry.username.isNotBlank()) {
                    card.addView(TextView(this).apply {
                        text = entry.username
                        setTextColor(mutedColor)
                        textSize = 13f
                    })
                }
                val lp = LinearLayout.LayoutParams(
                    LinearLayout.LayoutParams.MATCH_PARENT,
                    LinearLayout.LayoutParams.WRAP_CONTENT
                ).apply { bottomMargin = dp(8) }
                listContainer.addView(card, lp)
            }
        }

        searchInput.addTextChangedListener(object : TextWatcher {
            override fun beforeTextChanged(s: CharSequence?, start: Int, count: Int, after: Int) {}
            override fun onTextChanged(s: CharSequence?, start: Int, before: Int, count: Int) {
                renderList(s?.toString() ?: "")
            }
            override fun afterTextChanged(s: Editable?) {}
        })

        renderList("")
        setContentView(root)
    }

    private fun returnCredentials(entry: EntryItem) {
        val presentation = RemoteViews(packageName, android.R.layout.simple_list_item_1).apply {
            setTextViewText(android.R.id.text1, entry.title)
        }
        val builder = Dataset.Builder(presentation)
        var attached = false

        usernameId?.let { id ->
            builder.setValue(id, AutofillValue.forText(entry.username), presentation)
            attached = true
        }
        passwordId?.let { id ->
            builder.setValue(id, AutofillValue.forText(entry.password), presentation)
            attached = true
        }

        if (!attached) {
            val fallback = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
                intent.getParcelableArrayListExtra(VaultKeyAutofillService.EXTRA_ALL_IDS, AutofillId::class.java)
            } else {
                @Suppress("DEPRECATION")
                intent.getParcelableArrayListExtra(VaultKeyAutofillService.EXTRA_ALL_IDS)
            }
            fallback?.firstOrNull()?.let { id ->
                builder.setValue(id, AutofillValue.forText(entry.password), presentation)
                attached = true
            }
        }

        if (!attached) {
            finish()
            return
        }

        val reply = Intent().apply {
            putExtra(AutofillManager.EXTRA_AUTHENTICATION_RESULT, builder.build())
        }
        setResult(RESULT_OK, reply)
        finish()
    }
}
