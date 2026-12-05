package com.compost;

import android.view.View;

/** Creates and updates a native view on the Android UI thread. */
public interface CompostPlatformViewFactory {
    View create();

    default void update(View view) {}

    /** Clears transient state just before Compost detaches the view for release. */
    default void reset(View view) {}

    default void release(View view) {}
}
