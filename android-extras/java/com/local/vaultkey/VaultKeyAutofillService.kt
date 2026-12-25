package com.local.vaultkey

import android.app.PendingIntent
import android.app.assist.AssistStructure
import android.content.Intent
import android.os.Build
import android.os.CancellationSignal
import android.service.autofill.AutofillService
import android.service.autofill.Dataset
import android.service.autofill.FillCallback
import android.service.autofill.FillRequest
import android.service.autofill.FillResponse
import android.service.autofill.SaveCallback
import android.service.autofill.SaveRequest
import android.text.InputType
import android.view.autofill.AutofillId
import android.widget.RemoteViews

/**
 * Native Android AutofillService for VaultKey (v0.8.0).
 *
 * Detects login/password fields across native apps and browsers (including HTML hints),
 * then displays an authenticated "Unlock VaultKey" prompt backed by VaultKeyAutofillActivity.
 * Once unlocked, the Activity returns a real Dataset via EXTRA_AUTHENTICATION_RESULT
 * so Android fills both username and password automatically.
 */
class VaultKeyAutofillService : AutofillService() {

    data class ParsedFields(
        var usernameId: AutofillId? = null,
        var passwordId: AutofillId? = null,
        var webDomain: String? = null,
        val fallbackIds: MutableList<AutofillId> = mutableListOf()
    )

    override fun onFillRequest(
        request: FillRequest,
        cancellationSignal: CancellationSignal,
        callback: FillCallback
    ) {
        val contexts = request.fillContexts
        if (contexts.isEmpty()) {
            callback.onSuccess(null)
            return
        }

        val structure = contexts.last().structure
        val parsed = ParsedFields()
        for (i in 0 until structure.windowNodeCount) {
            val root = structure.getWindowNodeAt(i).rootViewNode
            traverseNode(root, parsed)
        }

        val primaryIds = mutableListOf<AutofillId>().apply {
            parsed.usernameId?.let { add(it) }
            parsed.passwordId?.let { add(it) }
        }
        if (primaryIds.isEmpty()) {
            primaryIds.addAll(parsed.fallbackIds)
        }
        if (primaryIds.isEmpty()) {
            callback.onSuccess(null)
            return
        }

        val authIntent = Intent(this, VaultKeyAutofillActivity::class.java).apply {
            putExtra(EXTRA_USERNAME_ID, parsed.usernameId)
            putExtra(EXTRA_PASSWORD_ID, parsed.passwordId)
            putExtra(EXTRA_WEB_DOMAIN, parsed.webDomain ?: "")
            putExtra(EXTRA_CALLING_PACKAGE, structure.activityComponent?.packageName ?: "")
            putParcelableArrayListExtra(EXTRA_ALL_IDS, ArrayList(primaryIds))
        }

        // Android 12+ requires FLAG_MUTABLE so the system can attach EXTRA_ASSIST_STRUCTURE
        // and EXTRA_AUTHENTICATION_RESULT metadata to the autofill Intent.
        val flags = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) {
            PendingIntent.FLAG_UPDATE_CURRENT or PendingIntent.FLAG_MUTABLE
        } else {
            PendingIntent.FLAG_UPDATE_CURRENT
        }

        val pendingIntent = PendingIntent.getActivity(this, 2001, authIntent, flags)

        val presentation = RemoteViews(packageName, android.R.layout.simple_list_item_1).apply {
            setTextViewText(android.R.id.text1, getString(R.string.vaultkey_autofill_prompt))
        }

        val responseBuilder = FillResponse.Builder()
            .setAuthentication(primaryIds.toTypedArray(), pendingIntent.intentSender, presentation)

        // Also provide a dataset entry as fallback for keyboards/OEMs that ignore response-level auth.
        try {
            val dsBuilder = Dataset.Builder(presentation)
            primaryIds.forEach { dsBuilder.setValue(it, null) }
            dsBuilder.setAuthentication(pendingIntent.intentSender)
            responseBuilder.addDataset(dsBuilder.build())
        } catch (_: Exception) {
            // Response-level authentication already handles the prompt on standard Android builds.
        }

        callback.onSuccess(responseBuilder.build())
    }

    override fun onSaveRequest(request: SaveRequest, callback: SaveCallback) {
        callback.onSuccess()
    }

    private fun traverseNode(node: AssistStructure.ViewNode?, parsed: ParsedFields) {
        if (node == null) return

        if (parsed.webDomain.isNullOrBlank() && !node.webDomain.isNullOrBlank()) {
            parsed.webDomain = node.webDomain
        }

        val id = node.autofillId
        if (id != null && node.autofillType != android.view.View.AUTOFILL_TYPE_NONE) {
            val hints = node.autofillHints?.map { it.lowercase() } ?: emptyList()
            val htmlType = node.htmlInfo?.attributes
                ?.firstOrNull { it.first.equals("type", ignoreCase = true) }
                ?.second
                ?.lowercase() ?: ""
            val htmlName = node.htmlInfo?.attributes
                ?.firstOrNull { it.first.equals("name", ignoreCase = true) }
                ?.second
                ?.lowercase() ?: ""
            val hintText = (node.hint ?: "").lowercase()
            val idEntry = (node.idEntry ?: "").lowercase()

            val inputType = node.inputType
            val inputClass = inputType and InputType.TYPE_MASK_CLASS
            val variation = inputType and InputType.TYPE_MASK_VARIATION

            val isPasswordType = inputClass == InputType.TYPE_CLASS_TEXT && (
                variation == InputType.TYPE_TEXT_VARIATION_PASSWORD ||
                    variation == InputType.TYPE_TEXT_VARIATION_WEB_PASSWORD ||
                    variation == InputType.TYPE_TEXT_VARIATION_VISIBLE_PASSWORD
                )
            val isPassword = isPasswordType ||
                htmlType == "password" ||
                hints.any { it.contains("password") } ||
                idEntry.contains("password") || idEntry.contains("passwd") ||
                hintText.contains("password") || hintText.contains("\u043f\u0430\u0440\u043e\u043b\u044c")

            val isEmailOrUserType = inputClass == InputType.TYPE_CLASS_TEXT && (
                variation == InputType.TYPE_TEXT_VARIATION_EMAIL_ADDRESS ||
                    variation == InputType.TYPE_TEXT_VARIATION_WEB_EMAIL_ADDRESS
                )
            val isUsername = !isPassword && (
                isEmailOrUserType ||
                    htmlType == "email" ||
                    hints.any { it.contains("username") || it.contains("email") } ||
                    htmlName.contains("user") || htmlName.contains("email") || htmlName.contains("login") ||
                    idEntry.contains("user") || idEntry.contains("email") || idEntry.contains("login") ||
                    hintText.contains("email") || hintText.contains("username") || hintText.contains("login") ||
                    hintText.contains("\u043b\u043e\u0433\u0438\u043d") || hintText.contains("\u043f\u043e\u0447\u0442\u0430")
                )

            if (isPassword && parsed.passwordId == null) {
                parsed.passwordId = id
            } else if (isUsername && parsed.usernameId == null) {
                parsed.usernameId = id
            } else if (node.htmlInfo?.tag.equals("input", ignoreCase = true) &&
                (htmlType == "text" || htmlType.isEmpty()) &&
                parsed.fallbackIds.size < 2
            ) {
                parsed.fallbackIds.add(id)
            }
        }

        for (i in 0 until node.childCount) {
            traverseNode(node.getChildAt(i), parsed)
        }
    }

    companion object {
        const val EXTRA_USERNAME_ID = "vaultkey_username_id"
        const val EXTRA_PASSWORD_ID = "vaultkey_password_id"
        const val EXTRA_WEB_DOMAIN = "vaultkey_web_domain"
        const val EXTRA_CALLING_PACKAGE = "vaultkey_calling_package"
        const val EXTRA_ALL_IDS = "vaultkey_all_ids"
    }
}
