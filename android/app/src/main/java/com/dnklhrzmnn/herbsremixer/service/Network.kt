package com.dnklhrzmnn.herbsremixer.service

import android.content.Context
import android.net.ConnectivityManager
import android.net.NetworkCapabilities

/**
 * Settings ▸ Wi-Fi only for lookups (SPECIFICATION.md §12): lookups go out only while the phone is online and, with
 * Wi-Fi only on, its link is Wi-Fi or Ethernet (not mobile data).
 */
fun lookupsAllowed(online: Boolean, unmeteredLink: Boolean, wifiOnly: Boolean): Boolean = online && (!wifiOnly || unmeteredLink)

fun lookupsAllowed(context: Context, wifiOnly: Boolean): Boolean {
    val cm = context.getSystemService(ConnectivityManager::class.java) ?: return false
    val caps = cm.getNetworkCapabilities(cm.activeNetwork) ?: return false
    val online = caps.hasCapability(NetworkCapabilities.NET_CAPABILITY_INTERNET)
    val local = caps.hasTransport(NetworkCapabilities.TRANSPORT_WIFI) || caps.hasTransport(NetworkCapabilities.TRANSPORT_ETHERNET)
    return lookupsAllowed(online, local, wifiOnly)
}
