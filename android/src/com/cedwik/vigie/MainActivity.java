package com.cedwik.vigie;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.Intent;
import android.graphics.Bitmap;
import android.net.Uri;
import android.os.Bundle;
import android.os.Handler;
import android.os.Looper;
import android.view.View;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.JavascriptInterface;
import android.webkit.WebViewClient;

import java.net.URLEncoder;

/** Affiche le site Vigie en plein écran, déjà connecté, sur l'adresse qui répond. */
public class MainActivity extends Activity {
    static final String EXTRA_SYMBOL = "symbol";
    private WebView web;
    private View loading, offline;
    private String base;

    @SuppressLint("SetJavaScriptEnabled")
    @Override
    protected void onCreate(Bundle b) {
        super.onCreate(b);
        // raccourci « Connexion » (l'écran de connexion n'est pas ouvert aux autres applis)
        if (!Api.configured(this) || "com.cedwik.vigie.SETUP".equals(getIntent().getAction())) {
            startActivity(new Intent(this, SetupActivity.class));
            finish();
            return;
        }
        setContentView(R.layout.activity_main);
        web = findViewById(R.id.web);
        loading = findViewById(R.id.loading);
        offline = findViewById(R.id.offline);
        findViewById(R.id.retry).setOnClickListener(v -> connect(symbolOf(getIntent())));
        findViewById(R.id.edit).setOnClickListener(v -> startActivity(new Intent(this, SetupActivity.class)));

        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setDomStorageEnabled(true);
        web.clearCache(true);   // repart toujours des fichiers actuels du serveur (le site est léger)
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        web.setBackgroundColor(getColor(R.color.bg));
        web.setWebChromeClient(new WebChromeClient());   // nécessaire pour confirm() / prompt() du site
        // téléchargements (APK, sauvegardes…) : confiés au navigateur du téléphone, qui sait les enregistrer
        web.setDownloadListener((url, ua, disposition, mime, length) -> {
            Uri u = Uri.parse(url);
            if ("https".equals(u.getScheme()) || "http".equals(u.getScheme())) {
                try { startActivity(new Intent(Intent.ACTION_VIEW, u)); } catch (Exception ignored) { }
            }
        });
        web.setWebViewClient(new WebViewClient() {
            @Override
            public boolean shouldOverrideUrlLoading(WebView v, WebResourceRequest r) {
                Uri u = r.getUrl();
                if (base != null && sameOrigin(u, Uri.parse(base))) return false;
                // liens externes (GitHub…) : navigateur du téléphone, pour les seules adresses web
                if ("https".equals(u.getScheme()) || "http".equals(u.getScheme())) {
                    try { startActivity(new Intent(Intent.ACTION_VIEW, u)); } catch (Exception ignored) { }
                }
                return true;
            }

            @Override
            public void onPageStarted(WebView v, String url, Bitmap f) {
                // le jeton n'est remis qu'aux pages du serveur configuré
                ownPage = base != null && url != null && sameOrigin(Uri.parse(url), Uri.parse(base));
            }

            @Override
            public void onPageFinished(WebView v, String url) {
                loading.setVisibility(View.GONE);
                web.setVisibility(View.VISIBLE);
            }
        });
        web.addJavascriptInterface(new Bridge(), "NidPieApp");
        connect(symbolOf(getIntent()));
    }

    /** Page actuellement chargée = serveur configuré (mis à jour au début de chaque chargement). */
    private volatile boolean ownPage = false;

    /** Pont lu par le site au démarrage : remplace l'ancien ?code= dans l'adresse (qui finissait dans les journaux). */
    private final class Bridge {
        @JavascriptInterface
        public String code() {
            return ownPage ? Api.code(MainActivity.this) : "";
        }
    }

    @Override
    protected void onNewIntent(Intent i) {
        super.onNewIntent(i);
        if ("com.cedwik.vigie.SETUP".equals(i.getAction())) {
            startActivity(new Intent(this, SetupActivity.class));
            return;
        }
        String sym = symbolOf(i);
        if (sym != null && base != null) {
            // appui sur une ligne du widget : ouvrir ce symbole
            web.evaluateJavascript("window.vigieOpen && window.vigieOpen(" + org.json.JSONObject.quote(sym) + ")", null);
        }
    }

    @Override
    protected void onPause() {
        super.onPause();
        WidgetProvider.refreshAll(this);
    }

    /** Même schéma, même hôte et même port que le serveur. */
    private static boolean sameOrigin(Uri a, Uri b) {
        return a.getScheme() != null && a.getScheme().equals(b.getScheme())
                && a.getHost() != null && a.getHost().equalsIgnoreCase(b.getHost())
                && port(a) == port(b);
    }

    private static int port(Uri u) {
        return u.getPort() != -1 ? u.getPort() : "https".equals(u.getScheme()) ? 443 : 80;
    }

    private static String symbolOf(Intent i) { return i == null ? null : i.getStringExtra(EXTRA_SYMBOL); }

    private void connect(String symbol) {
        offline.setVisibility(View.GONE);
        loading.setVisibility(View.VISIBLE);
        new Thread(() -> {
            String b = Api.reachable(this);
            new Handler(Looper.getMainLooper()).post(() -> {
                if (b == null) {
                    loading.setVisibility(View.GONE);
                    offline.setVisibility(View.VISIBLE);
                    return;
                }
                base = b;
                try {
                    String url = b + "/?app=android";
                    if (symbol != null) url += "&symbol=" + URLEncoder.encode(symbol, "UTF-8");
                    web.loadUrl(url);
                } catch (Exception e) {
                    web.loadUrl(b);
                }
            });
        }).start();
    }

    @Override
    public void onBackPressed() {
        if (web != null && web.getVisibility() == View.VISIBLE) {
            // ferme d'abord une fenêtre ou un menu ouvert sur le site
            web.evaluateJavascript("window.vigieBack ? window.vigieBack() : false", r -> {
                if (!"true".equals(r)) finish();
            });
            return;
        }
        super.onBackPressed();
    }
}
