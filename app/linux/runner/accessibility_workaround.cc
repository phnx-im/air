// SPDX-FileCopyrightText: 2026 Phoenix R&D GmbH <hello@phnx.im>
//
// SPDX-License-Identifier: AGPL-3.0-or-later

#include "accessibility_workaround.h"

#include <atk/atk.h>

#include <initializer_list>

// The view whose accessible provides the extents of Flutter's AtkPlug.
static GtkWidget *view_widget = nullptr;

static void (*original_socket_embed)(AtkSocket *, const gchar *) = nullptr;
static gint (*original_view_get_n_children)(AtkObject *) = nullptr;

// Keeps the state of the socket local. at-spi2-atk's embed hook replaces it
// with a blocking D-Bus call to the plug, which lives on this thread.
static void socket_embed(AtkSocket *socket, const gchar *plug_id)
{
  AtkObjectClass *klass = ATK_OBJECT_GET_CLASS(socket);
  auto ref_state_set = klass->ref_state_set;
  original_socket_embed(socket, plug_id);
  klass->ref_state_set = ref_state_set;
}

// Reports the extents of the view widget, which GTK computes locally, instead
// of asking the socket over D-Bus.
static void view_get_extents(AtkComponent *, gint *x, gint *y, gint *width,
                             gint *height, AtkCoordType coord_type)
{
  AtkObject *accessible =
      view_widget != nullptr ? gtk_widget_get_accessible(view_widget) : nullptr;
  if (accessible == nullptr || !ATK_IS_COMPONENT(accessible))
  {
    for (gint *value : {x, y, width, height})
    {
      if (value != nullptr)
      {
        *value = -1;
      }
    }
    return;
  }
  atk_component_get_extents(ATK_COMPONENT(accessible), x, y, width, height,
                            coord_type);
}

static void view_get_position(AtkComponent *component, gint *x, gint *y,
                              AtkCoordType coord_type)
{
  view_get_extents(component, x, y, nullptr, nullptr, coord_type);
}

static void view_get_size(AtkComponent *component, gint *width, gint *height)
{
  view_get_extents(component, nullptr, nullptr, width, height, ATK_XY_WINDOW);
}

// at-spi2-atk replaces the extents methods of the plug when it receives the
// Embedded message, and then calls this method. Restore ours here.
static gint view_get_n_children(AtkObject *accessible)
{
  if (ATK_IS_COMPONENT(accessible))
  {
    AtkComponentIface *iface = ATK_COMPONENT_GET_IFACE(accessible);
    iface->get_extents = view_get_extents;
    iface->get_position = view_get_position;
    iface->get_size = view_get_size;
  }
  return original_view_get_n_children(accessible);
}

void accessibility_workaround_install()
{
  // GTK has already loaded at-spi2-atk, which installed its embed hook.
  AtkSocketClass *klass =
      ATK_SOCKET_CLASS(g_type_class_ref(ATK_TYPE_SOCKET));
  if (original_socket_embed == nullptr && klass->embed != nullptr)
  {
    original_socket_embed = klass->embed;
    klass->embed = socket_embed;
  }
}

void accessibility_workaround_attach(FlView *view)
{
  // The view accessible is a private type of the Flutter engine, which is
  // registered once a view has been created.
  GType type = g_type_from_name("FlViewAccessible");
  if (type == 0)
  {
    g_warning("FlViewAccessible not found, accessibility workaround disabled");
    return;
  }

  view_widget = GTK_WIDGET(view);
  g_object_add_weak_pointer(G_OBJECT(view),
                            reinterpret_cast<gpointer *>(&view_widget));

  AtkObjectClass *klass = ATK_OBJECT_CLASS(g_type_class_ref(type));
  if (original_view_get_n_children == nullptr)
  {
    original_view_get_n_children = klass->get_n_children;
    klass->get_n_children = view_get_n_children;
  }
}
