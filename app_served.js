import { createHotContext as __vite__createHotContext } from "/@vite/client";import.meta.hot = __vite__createHotContext("/src/App.vue");import { defineComponent as _defineComponent } from "/node_modules/.vite/deps/vue.js?v=83d31a78";
import { computed, onMounted, onUnmounted, ref } from "/node_modules/.vite/deps/vue.js?v=83d31a78";
import { listen } from "/node_modules/.vite/deps/@tauri-apps_api_event.js?v=83d31a78";
import { api, messageOf } from "/src/lib/api.ts?t=1796023918870";
import CompletionAnim from "/src/components/CompletionAnim.vue?t=1796023918977";
import { playRemindSound } from "/src/lib/remindSound.ts?t=1796023918968";
import { dateLabel, todayString } from "/src/lib/date.ts?t=1796023918955";
import { useCollections } from "/src/stores/collections.ts?t=1796023918972";
import { useDock } from "/src/stores/dock.ts?t=1796023918977";
import { useSettings } from "/src/stores/settings.ts?t=1796023918975";
import { useUi } from "/src/stores/ui.ts?t=1796023918977";
import { useTodos } from "/src/stores/todos.ts?t=1796023918977";
import ContextMenu from "/src/components/ContextMenu.vue?t=1796023918977";
import QuadrantView from "/src/components/QuadrantView.vue?t=1796023918977";
import ConfirmDialog from "/src/components/ConfirmDialog.vue?t=1796023918977";
import MainNav from "/src/components/MainNav.vue?t=1796023918977";
import OverdueAskDialog from "/src/components/OverdueAskDialog.vue?t=1796023918977";
import MonthBoard from "/src/components/MonthBoard.vue?t=1796023918977";
import QuickAdd from "/src/components/QuickAdd.vue?t=1796023918977";
import NoteDocument from "/src/components/NoteDocument.vue?t=1796023918977";
import NoteLibrary from "/src/components/NoteLibrary.vue?t=1796023918977";
import SideRail from "/src/components/SideRail.vue?t=1796023918977";
import TodoEditDialog from "/src/components/TodoEditDialog.vue?t=1796023918977";
import Toast from "/src/components/Toast.vue?t=1796023918977";
import TopBar from "/src/components/TopBar.vue?t=1796023918977";
import TodoList from "/src/components/TodoList.vue?t=1796023918977";
import TrashView from "/src/components/TrashView.vue?t=1796023918977";
import WeekBoard from "/src/components/WeekBoard.vue?t=1796023918977";
const _sfc_main = /* @__PURE__ */ _defineComponent({
  __name: "App",
  setup(__props, { expose: __expose }) {
    __expose();
    const settings = useSettings();
    const todos = useTodos();
    const collections = useCollections();
    const dock = useDock();
    const ui = useUi();
    const ready = ref(false);
    const failure = ref("");
    const date = ref(dateLabel());
    const overdueAsk = ref(false);
    let askTimer;
    let clock;
    let collapseTimer;
    const unlisteners = [];
    function idle() {
      if (document.querySelector(".popover, .menu, .dialog, .list-dialog")) return false;
      const active = document.activeElement;
      if (active instanceof HTMLTextAreaElement || active instanceof HTMLInputElement) {
        return active.value.trim() === "";
      }
      return true;
    }
    function onMouseOut(event) {
      if (event.relatedTarget || collapseTimer) return;
      if (!settings.current?.autoCollapse || !dock.docked || dock.collapsed) return;
      collapseTimer = window.setTimeout(() => {
        collapseTimer = void 0;
        if (idle()) dock.collapse();
      }, 260);
    }
    function onPointerMove() {
      if (collapseTimer) {
        window.clearTimeout(collapseTimer);
        collapseTimer = void 0;
      }
      dock.expandOnHover();
    }
    onMounted(async () => {
      window.addEventListener("keydown", onAppKeydown);
      try {
        await Promise.all([settings.load(), collections.load(), dock.load()]);
        await todos.load();
        ready.value = true;
      } catch (error) {
        failure.value = messageOf(error);
      }
      clock = window.setInterval(() => {
        const label = dateLabel();
        if (label !== date.value) {
          date.value = label;
          if (ready.value) todos.load();
        }
      }, 3e4);
      if (!ready.value) return;
      void api.data.consumeRecoveryNotice().then((message) => {
        if (message) ui.notify(message);
      });
      unlisteners.push(await listen("todos-changed", () => todos.load()));
      unlisteners.push(
        await listen("focus-quick-add", () => {
          const input = document.querySelector(".composer .input");
          input?.focus();
        })
      );
      document.addEventListener("mouseout", onMouseOut);
      document.addEventListener("pointermove", onPointerMove);
      document.addEventListener("visibilitychange", () => {
        if (document.visibilityState !== "visible") return;
        const label = dateLabel();
        if (label !== date.value) {
          date.value = label;
          if (ready.value) todos.load();
        }
      });
      scheduleOverdueAsk();
      reminderTimer = window.setInterval(reminderTick, 6e4);
      void reminderTick();
    });
    function scheduleOverdueAsk() {
      window.clearTimeout(askTimer);
      askTimer = window.setTimeout(async () => {
        const current = settings.current;
        if (!current || current.overdueMode !== "ask") return;
        const today = todayString();
        if (current.overdueAskedOn === today) return;
        if (document.querySelector(".dialog, .popover, .menu, .list-dialog")) {
          askTimer = window.setTimeout(scheduleOverdueAsk, 4e3);
          return;
        }
        const tasks = await api.todos.overdueAsk();
        if (!tasks.length) return;
        await settings.patch({ overdueAskedOn: today });
        overdueAsk.value = true;
      }, 1200);
    }
    async function closeOverdueAsk() {
      overdueAsk.value = false;
      await todos.load();
    }
    onUnmounted(() => {
      window.removeEventListener("keydown", onAppKeydown);
      window.clearInterval(clock);
      window.clearTimeout(collapseTimer);
      window.clearTimeout(askTimer);
      window.clearInterval(reminderTimer);
      unlisteners.forEach((unlisten) => unlisten());
      document.removeEventListener("mouseout", onMouseOut);
      document.removeEventListener("pointermove", onPointerMove);
    });
    const notifiedReminders = /* @__PURE__ */ new Set();
    let reminderTimer;
    function inDnd(now, start, end) {
      const minutes = now.getHours() * 60 + now.getMinutes();
      const toMinutes = (t) => {
        const [h, m] = t.split(":").map(Number);
        return (h || 0) * 60 + (m || 0);
      };
      const s = toMinutes(start);
      const e = toMinutes(end);
      return s <= e ? minutes >= s && minutes < e : minutes >= s || minutes < e;
    }
    async function reminderTick() {
      try {
        const due = await invokeListReminders();
        const cfg = settings.current;
        ui.badge = due.length;
        if (!cfg?.notifySystem || !due.length) return;
        const now = /* @__PURE__ */ new Date();
        if (inDnd(now, cfg.dndStart ?? "22:00", cfg.dndEnd ?? "08:00")) return;
        const today = (/* @__PURE__ */ new Date()).toISOString().slice(0, 10);
        const fresh = due.filter((t) => !notifiedReminders.has(t.id) && (t.remindAt ?? "").slice(0, 10) === today);
        if (!fresh.length) return;
        const { isPermissionGranted, requestPermission, sendNotification } = await import("/node_modules/.vite/deps/@tauri-apps_plugin-notification.js?v=83d31a78");
        let granted = await isPermissionGranted();
        if (!granted) granted = await requestPermission() === "granted";
        if (!granted) return;
        for (const t of fresh) {
          notifiedReminders.add(t.id);
          sendNotification({ title: "LiteDo 提醒", body: t.title });
          playRemindSound(settings.current?.remindSound || "ring-default");
        }
      } catch {
      }
    }
    function isTypingTarget(el) {
      const t = el;
      if (!t) return false;
      const tag = t.tagName;
      return tag === "INPUT" || tag === "TEXTAREA" || tag === "SELECT" || t.isContentEditable;
    }
    function onAppKeydown(event) {
      if (event.ctrlKey || event.metaKey || event.altKey || event.repeat) return;
      if (isTypingTarget(event.target)) return;
      const key = event.key;
      if (key === "n" || key === "N" || key === "/") {
        event.preventDefault();
        document.querySelector(".quickadd .input")?.focus();
        return;
      }
      const viewKeys = { "1": "today", "2": "week", "3": "month", "4": "unscheduled" };
      if (viewKeys[key]) {
        event.preventDefault();
        todos.open(viewKeys[key]);
        return;
      }
      if (key === "t" || key === "T") {
        event.preventDefault();
        todos.open("today");
        return;
      }
      if (key === "c" || key === "C") {
        event.preventDefault();
        void api.calendar.toggle();
        return;
      }
      if (key === "q" || key === "Q") {
        event.preventDefault();
        void api.searchExport.open();
      }
    }
    function invokeListReminders() {
      return api.todos.remindersDue();
    }
    const shellClass = computed(() => [
      `rail-${dock.railPosition}`,
      { collapsed: dock.collapsed, "at-edge": dock.docked }
    ]);
    const __returned__ = { settings, todos, collections, dock, ui, ready, failure, date, overdueAsk, get askTimer() {
      return askTimer;
    }, set askTimer(v) {
      askTimer = v;
    }, get clock() {
      return clock;
    }, set clock(v) {
      clock = v;
    }, get collapseTimer() {
      return collapseTimer;
    }, set collapseTimer(v) {
      collapseTimer = v;
    }, unlisteners, idle, onMouseOut, onPointerMove, scheduleOverdueAsk, closeOverdueAsk, notifiedReminders, get reminderTimer() {
      return reminderTimer;
    }, set reminderTimer(v) {
      reminderTimer = v;
    }, inDnd, reminderTick, isTypingTarget, onAppKeydown, invokeListReminders, shellClass, get api() {
      return api;
    }, CompletionAnim, ContextMenu, QuadrantView, ConfirmDialog, MainNav, OverdueAskDialog, MonthBoard, QuickAdd, NoteDocument, NoteLibrary, SideRail, TodoEditDialog, Toast, TopBar, TodoList, TrashView, WeekBoard };
    Object.defineProperty(__returned__, "__isScriptSetup", { enumerable: false, value: true });
    return __returned__;
  }
});
import { createElementVNode as _createElementVNode, toDisplayString as _toDisplayString, openBlock as _openBlock, createElementBlock as _createElementBlock, createCommentVNode as _createCommentVNode, createVNode as _createVNode, createBlock as _createBlock, Fragment as _Fragment, normalizeClass as _normalizeClass, normalizeStyle as _normalizeStyle } from "/node_modules/.vite/deps/vue.js?v=83d31a78";
const _hoisted_1 = {
  key: 0,
  class: "startup-error"
};
const _hoisted_2 = { class: "panel" };
const _hoisted_3 = { class: "content" };
function _sfc_render(_ctx, _cache, $props, $setup, $data, $options) {
  return _openBlock(), _createElementBlock(
    _Fragment,
    null,
    [
      $setup.failure ? (_openBlock(), _createElementBlock("div", _hoisted_1, [
        _cache[4] || (_cache[4] = _createElementVNode(
          "p",
          null,
          "LiteDo 启动时遇到问题：",
          -1
          /* CACHED */
        )),
        _createElementVNode(
          "p",
          null,
          _toDisplayString($setup.failure),
          1
          /* TEXT */
        )
      ])) : (_openBlock(), _createElementBlock(
        "div",
        {
          key: 1,
          class: _normalizeClass(["shell", $setup.shellClass]),
          style: _normalizeStyle($setup.dock.shellStyle)
        },
        [
          _createVNode($setup["SideRail"], {
            class: "rail",
            side: $setup.dock.railPosition,
            floating: !$setup.dock.docked
          }, null, 8, ["side", "floating"]),
          _createElementVNode("section", _hoisted_2, [
            _createVNode($setup["TopBar"], { date: $setup.date }, null, 8, ["date"]),
            _createElementVNode("div", _hoisted_3, [
              $setup.ui.noteId ? (_openBlock(), _createBlock($setup["NoteDocument"], {
                key: 0,
                "note-id": $setup.ui.noteId,
                onClose: _cache[0] || (_cache[0] = ($event) => $setup.ui.noteId = null),
                onOpenWindow: _cache[1] || (_cache[1] = ($event) => $setup.api.notes.openWindow($setup.ui.noteId))
              }, null, 8, ["note-id"])) : $setup.ui.library ? (_openBlock(), _createBlock($setup["NoteLibrary"], { key: 1 })) : (_openBlock(), _createElementBlock(
                _Fragment,
                { key: 2 },
                [
                  $setup.todos.view !== "quadrant" ? (_openBlock(), _createBlock($setup["MainNav"], { key: 0 })) : _createCommentVNode("v-if", true),
                  $setup.todos.view === "quadrant" ? (_openBlock(), _createBlock($setup["QuadrantView"], { key: 1 })) : $setup.todos.view === "trash" ? (_openBlock(), _createBlock($setup["TrashView"], { key: 2 })) : $setup.todos.view === "week" ? (_openBlock(), _createBlock($setup["WeekBoard"], { key: 3 })) : $setup.todos.view === "month" ? (_openBlock(), _createBlock($setup["MonthBoard"], { key: 4 })) : (_openBlock(), _createElementBlock(
                    _Fragment,
                    { key: 5 },
                    [
                      $setup.ready ? (_openBlock(), _createBlock($setup["QuickAdd"], { key: 0 })) : _createCommentVNode("v-if", true),
                      _createVNode($setup["TodoList"])
                    ],
                    64
                    /* STABLE_FRAGMENT */
                  ))
                ],
                64
                /* STABLE_FRAGMENT */
              ))
            ])
          ])
        ],
        6
        /* CLASS, STYLE */
      )),
      _createVNode($setup["ContextMenu"]),
      _createVNode($setup["ConfirmDialog"]),
      $setup.ui.editor ? (_openBlock(), _createBlock($setup["TodoEditDialog"], {
        key: 2,
        todo: $setup.ui.editor.todo,
        "parent-id": $setup.ui.editor.parentId,
        onClose: _cache[2] || (_cache[2] = ($event) => $setup.ui.closeEditor())
      }, null, 8, ["todo", "parent-id"])) : _createCommentVNode("v-if", true),
      $setup.overdueAsk ? (_openBlock(), _createBlock($setup["OverdueAskDialog"], {
        key: 3,
        onClose: $setup.closeOverdueAsk
      })) : _createCommentVNode("v-if", true),
      $setup.ui.completion ? (_openBlock(), _createBlock($setup["CompletionAnim"], {
        key: 4,
        anim: $setup.settings.current?.completionAnim || "cat",
        "todo-id": $setup.ui.completion.todoId,
        onDone: _cache[3] || (_cache[3] = ($event) => $setup.ui.completion = null)
      }, null, 8, ["anim", "todo-id"])) : _createCommentVNode("v-if", true),
      _createVNode($setup["Toast"])
    ],
    64
    /* STABLE_FRAGMENT */
  );
}
import "/src/App.vue?vue&type=style&index=0&scoped=7a7a37b1&lang.css";
_sfc_main.__hmrId = "7a7a37b1";
typeof __VUE_HMR_RUNTIME__ !== "undefined" && __VUE_HMR_RUNTIME__.createRecord(_sfc_main.__hmrId, _sfc_main);
import.meta.hot.on("file-changed", ({ file }) => {
  __VUE_HMR_RUNTIME__.CHANGED_FILE = file;
});
import.meta.hot.accept((mod) => {
  if (!mod) return;
  const { default: updated, _rerender_only } = mod;
  if (_rerender_only) {
    __VUE_HMR_RUNTIME__.rerender(updated.__hmrId, updated.render);
  } else {
    __VUE_HMR_RUNTIME__.reload(updated.__hmrId, updated);
  }
});
import _export_sfc from "/@id/__x00__plugin-vue:export-helper";
export default /* @__PURE__ */ _export_sfc(_sfc_main, [["render", _sfc_render], ["__scopeId", "data-v-7a7a37b1"], ["__file", "D:/ZCodeData/.zcode/workspace/1795484045088-cb67d39a-6fcb-4e79-b868-2cbd7297e872/litedo/src/App.vue"]]);

//# sourceMappingURL=data:application/json;base64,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dGVudCI6WyI8c2NyaXB0IHNldHVwIGxhbmc9XCJ0c1wiPlxyXG4vLyDkuLvpnaLmnb/jgILnqpflj6PmmK/pgI/mmI7nmoTvvIzph4zpnaLmmK/pobXnrb7moI/lkozpnaLmnb/kuKTlnZfjgIJcclxuLy8g56qX5Y+j5q+U6Z2i5p2/5aSn5LiA5ZyI77ya6aG26YOo44CB5bqV6YOo44CB5Y+z5L6n5ZCE55WZ5LiA54K556m655m977yI5ZCM5Y6f54mI77yJ77yM6Z2i5p2/5ZCR5LiK6aG25Yiw56qX5Y+j6aG26YOo44CCXHJcbi8vIOmhteetvuagj+WcqOWTquS4gOS+p+i3n+edgOi0tOi+ueaWueW8j+i1sO+8jOaYr+mAj+eahO+8m+mdouadv+acieiHquW3seeahOW6leiJsuOAgeWchuinkuWSjOaPj+i+ueOAglxyXG4vL1xyXG4vLyDotLTovrnmlLbotbfvvIhBLTA2IOWIsCBBLTEx77yJ77yaXHJcbi8vIOKAnOS/neeVmemhteetvuKAneaXtueql+WPo+e8qeWIsOWPquWJqemhteetvuagj++8jOeVjOmdouS7jeaMieWxleW8gOaXtueahOWkp+Wwj+aOkueJiO+8m+m8oOagh+enu+i/m+adpeWwseWxleW8gOOAglxyXG4vLyDigJzlrozlhajpmpDol4/igJ3ml7bnqpflj6PmlbTkuKrol4/otbfmnaXvvIzlsY/luZXovrnnvJjnlZnkuIDmnaHmhJ/lupTmnaHvvIhTZW50aW5lbEFwcC52dWXvvInjgIJcclxuLy8g5byA552A6Ieq5Yqo5pS26LW344CB5bm25LiU6Z2i5p2/6LS05Zyo5omA6YCJ55qE5bGP5bmV6L6557yY5LiK5pe277yM6byg5qCH56a75byA5bm25LiU5rKh5pyJ5q2j5Zyo6L6T5YWl5oiW5by556qX77yM5bCx5pS26LW344CCXHJcblxyXG5pbXBvcnQgeyBjb21wdXRlZCwgb25Nb3VudGVkLCBvblVubW91bnRlZCwgcmVmIH0gZnJvbSAndnVlJ1xyXG5pbXBvcnQgeyBsaXN0ZW4sIHR5cGUgVW5saXN0ZW5GbiB9IGZyb20gJ0B0YXVyaS1hcHBzL2FwaS9ldmVudCdcclxuaW1wb3J0IHsgYXBpLCBtZXNzYWdlT2YgfSBmcm9tICcuL2xpYi9hcGknXHJcbmltcG9ydCBDb21wbGV0aW9uQW5pbSBmcm9tICcuL2NvbXBvbmVudHMvQ29tcGxldGlvbkFuaW0udnVlJ1xyXG5pbXBvcnQgeyBwbGF5UmVtaW5kU291bmQgfSBmcm9tICcuL2xpYi9yZW1pbmRTb3VuZCdcclxuaW1wb3J0IHsgZGF0ZUxhYmVsLCB0b2RheVN0cmluZyB9IGZyb20gJy4vbGliL2RhdGUnXHJcbmltcG9ydCB7IHVzZUNvbGxlY3Rpb25zIH0gZnJvbSAnLi9zdG9yZXMvY29sbGVjdGlvbnMnXHJcbmltcG9ydCB7IHVzZURvY2sgfSBmcm9tICcuL3N0b3Jlcy9kb2NrJ1xyXG5pbXBvcnQgeyB1c2VTZXR0aW5ncyB9IGZyb20gJy4vc3RvcmVzL3NldHRpbmdzJ1xyXG5pbXBvcnQgeyB1c2VVaSB9IGZyb20gJy4vc3RvcmVzL3VpJ1xyXG5pbXBvcnQgeyB1c2VUb2RvcyB9IGZyb20gJy4vc3RvcmVzL3RvZG9zJ1xyXG5pbXBvcnQgQ29udGV4dE1lbnUgZnJvbSAnLi9jb21wb25lbnRzL0NvbnRleHRNZW51LnZ1ZSdcclxuaW1wb3J0IFF1YWRyYW50VmlldyBmcm9tICcuL2NvbXBvbmVudHMvUXVhZHJhbnRWaWV3LnZ1ZSdcclxuaW1wb3J0IENvbmZpcm1EaWFsb2cgZnJvbSAnLi9jb21wb25lbnRzL0NvbmZpcm1EaWFsb2cudnVlJ1xyXG5pbXBvcnQgTWFpbk5hdiBmcm9tICcuL2NvbXBvbmVudHMvTWFpbk5hdi52dWUnXHJcbmltcG9ydCBPdmVyZHVlQXNrRGlhbG9nIGZyb20gJy4vY29tcG9uZW50cy9PdmVyZHVlQXNrRGlhbG9nLnZ1ZSdcclxuaW1wb3J0IE1vbnRoQm9hcmQgZnJvbSAnLi9jb21wb25lbnRzL01vbnRoQm9hcmQudnVlJ1xyXG5pbXBvcnQgUXVpY2tBZGQgZnJvbSAnLi9jb21wb25lbnRzL1F1aWNrQWRkLnZ1ZSdcclxuaW1wb3J0IE5vdGVEb2N1bWVudCBmcm9tICcuL2NvbXBvbmVudHMvTm90ZURvY3VtZW50LnZ1ZSdcclxuaW1wb3J0IE5vdGVMaWJyYXJ5IGZyb20gJy4vY29tcG9uZW50cy9Ob3RlTGlicmFyeS52dWUnXHJcbmltcG9ydCBTaWRlUmFpbCBmcm9tICcuL2NvbXBvbmVudHMvU2lkZVJhaWwudnVlJ1xyXG5pbXBvcnQgVG9kb0VkaXREaWFsb2cgZnJvbSAnLi9jb21wb25lbnRzL1RvZG9FZGl0RGlhbG9nLnZ1ZSdcclxuaW1wb3J0IFRvYXN0IGZyb20gJy4vY29tcG9uZW50cy9Ub2FzdC52dWUnXHJcbmltcG9ydCBUb3BCYXIgZnJvbSAnLi9jb21wb25lbnRzL1RvcEJhci52dWUnXHJcbmltcG9ydCBUb2RvTGlzdCBmcm9tICcuL2NvbXBvbmVudHMvVG9kb0xpc3QudnVlJ1xyXG5pbXBvcnQgVHJhc2hWaWV3IGZyb20gJy4vY29tcG9uZW50cy9UcmFzaFZpZXcudnVlJ1xyXG5pbXBvcnQgV2Vla0JvYXJkIGZyb20gJy4vY29tcG9uZW50cy9XZWVrQm9hcmQudnVlJ1xyXG5cclxuY29uc3Qgc2V0dGluZ3MgPSB1c2VTZXR0aW5ncygpXHJcbmNvbnN0IHRvZG9zID0gdXNlVG9kb3MoKVxyXG5jb25zdCBjb2xsZWN0aW9ucyA9IHVzZUNvbGxlY3Rpb25zKClcclxuY29uc3QgZG9jayA9IHVzZURvY2soKVxyXG5jb25zdCB1aSA9IHVzZVVpKClcclxuXHJcbmNvbnN0IHJlYWR5ID0gcmVmKGZhbHNlKVxyXG5jb25zdCBmYWlsdXJlID0gcmVmKCcnKVxyXG5jb25zdCBkYXRlID0gcmVmKGRhdGVMYWJlbCgpKVxyXG4vKiog6YC+5pyf5Lu75Yqh55qE4oCc5q+P5aSp6K+i6Zeu4oCd5by556qX77yIRi0wNu+8iSAqL1xyXG5jb25zdCBvdmVyZHVlQXNrID0gcmVmKGZhbHNlKVxyXG5sZXQgYXNrVGltZXI6IG51bWJlciB8IHVuZGVmaW5lZFxyXG5sZXQgY2xvY2s6IG51bWJlciB8IHVuZGVmaW5lZFxyXG5sZXQgY29sbGFwc2VUaW1lcjogbnVtYmVyIHwgdW5kZWZpbmVkXHJcbmNvbnN0IHVubGlzdGVuZXJzOiBVbmxpc3RlbkZuW10gPSBbXVxyXG5cclxuLyoqIOayoeacieato+WcqOWkhOeQhueahOi+k+WFpeaIluW8ueeql++8jOaJjeWPr+S7peiHquWKqOaUtui1tyAqL1xyXG5mdW5jdGlvbiBpZGxlKCk6IGJvb2xlYW4ge1xyXG4gIGlmIChkb2N1bWVudC5xdWVyeVNlbGVjdG9yKCcucG9wb3ZlciwgLm1lbnUsIC5kaWFsb2csIC5saXN0LWRpYWxvZycpKSByZXR1cm4gZmFsc2VcclxuICBjb25zdCBhY3RpdmUgPSBkb2N1bWVudC5hY3RpdmVFbGVtZW50XHJcbiAgaWYgKGFjdGl2ZSBpbnN0YW5jZW9mIEhUTUxUZXh0QXJlYUVsZW1lbnQgfHwgYWN0aXZlIGluc3RhbmNlb2YgSFRNTElucHV0RWxlbWVudCkge1xyXG4gICAgcmV0dXJuIGFjdGl2ZS52YWx1ZS50cmltKCkgPT09ICcnXHJcbiAgfVxyXG4gIHJldHVybiB0cnVlXHJcbn1cclxuXHJcbi8vIHJlbGF0ZWRUYXJnZXQg5Li656m677yM6K+05piO6byg5qCH56a75byA5LqG5pW05Liq56qX5Y+jXHJcbmZ1bmN0aW9uIG9uTW91c2VPdXQoZXZlbnQ6IE1vdXNlRXZlbnQpIHtcclxuICBpZiAoZXZlbnQucmVsYXRlZFRhcmdldCB8fCBjb2xsYXBzZVRpbWVyKSByZXR1cm5cclxuICBpZiAoIXNldHRpbmdzLmN1cnJlbnQ/LmF1dG9Db2xsYXBzZSB8fCAhZG9jay5kb2NrZWQgfHwgZG9jay5jb2xsYXBzZWQpIHJldHVyblxyXG4gIGNvbGxhcHNlVGltZXIgPSB3aW5kb3cuc2V0VGltZW91dCgoKSA9PiB7XHJcbiAgICBjb2xsYXBzZVRpbWVyID0gdW5kZWZpbmVkXHJcbiAgICBpZiAoaWRsZSgpKSBkb2NrLmNvbGxhcHNlKClcclxuICB9LCAyNjApXHJcbn1cclxuXHJcbmZ1bmN0aW9uIG9uUG9pbnRlck1vdmUoKSB7XHJcbiAgaWYgKGNvbGxhcHNlVGltZXIpIHtcclxuICAgIHdpbmRvdy5jbGVhclRpbWVvdXQoY29sbGFwc2VUaW1lcilcclxuICAgIGNvbGxhcHNlVGltZXIgPSB1bmRlZmluZWRcclxuICB9XHJcbiAgZG9jay5leHBhbmRPbkhvdmVyKClcclxufVxyXG5cclxub25Nb3VudGVkKGFzeW5jICgpID0+IHtcclxuICB3aW5kb3cuYWRkRXZlbnRMaXN0ZW5lcigna2V5ZG93bicsIG9uQXBwS2V5ZG93bilcclxuICB0cnkge1xyXG4gICAgYXdhaXQgUHJvbWlzZS5hbGwoW3NldHRpbmdzLmxvYWQoKSwgY29sbGVjdGlvbnMubG9hZCgpLCBkb2NrLmxvYWQoKV0pXHJcbiAgICBhd2FpdCB0b2Rvcy5sb2FkKClcclxuICAgIHJlYWR5LnZhbHVlID0gdHJ1ZVxyXG4gIH0gY2F0Y2ggKGVycm9yKSB7XHJcbiAgICBmYWlsdXJlLnZhbHVlID0gbWVzc2FnZU9mKGVycm9yKVxyXG4gIH1cclxuICAvLyDot6jov4fpm7bngrnlkI7mjaLml6XmnJ/vvIzlubbph43mlrDlj5bigJzku4rlpKnigJ3nmoTlvoXlip5cclxuICBjbG9jayA9IHdpbmRvdy5zZXRJbnRlcnZhbCgoKSA9PiB7XHJcbiAgICBjb25zdCBsYWJlbCA9IGRhdGVMYWJlbCgpXHJcbiAgICBpZiAobGFiZWwgIT09IGRhdGUudmFsdWUpIHtcclxuICAgICAgZGF0ZS52YWx1ZSA9IGxhYmVsXHJcbiAgICAgIGlmIChyZWFkeS52YWx1ZSkgdG9kb3MubG9hZCgpXHJcbiAgICB9XHJcbiAgfSwgMzBfMDAwKVxyXG4gIGlmICghcmVhZHkudmFsdWUpIHJldHVyblxyXG4gIC8vIOaVsOaNruW6k+W8guW4uOaBouWkjeeahOivtOaYju+8iFctMDXvvInvvJrlkK/liqjml7blkI7nq6/lhpnkuobmoIforrDmlofku7bvvIzov5nph4zor7vlh7rmnaXlvLnmj5DnpLpcclxuICB2b2lkIGFwaS5kYXRhLmNvbnN1bWVSZWNvdmVyeU5vdGljZSgpLnRoZW4oKG1lc3NhZ2UpID0+IHtcclxuICAgIGlmIChtZXNzYWdlKSB1aS5ub3RpZnkobWVzc2FnZSlcclxuICB9KVxyXG4gIC8vIOaXpeWOhueql+WPo+mHjOaUueS6huW+heWKnu+8jOi/memHjOi3n+edgOWIt+aWsFxyXG4gIHVubGlzdGVuZXJzLnB1c2goYXdhaXQgbGlzdGVuKCd0b2Rvcy1jaGFuZ2VkJywgKCkgPT4gdG9kb3MubG9hZCgpKSlcclxuICAvLyDlhajlsYDlv6vmjbfplK5cIuaJk+W8gOW/q+mAn+a3u+WKoFwi77yIUyDnu4TvvInvvJrpnaLmnb/lt7LmmL7npLrvvIzmiorlhYnmoIfmlL7ov5vovpPlhaXmoYZcclxuICB1bmxpc3RlbmVycy5wdXNoKFxyXG4gICAgYXdhaXQgbGlzdGVuKCdmb2N1cy1xdWljay1hZGQnLCAoKSA9PiB7XHJcbiAgICAgIGNvbnN0IGlucHV0ID0gZG9jdW1lbnQucXVlcnlTZWxlY3RvcjxIVE1MRWxlbWVudD4oJy5jb21wb3NlciAuaW5wdXQnKVxyXG4gICAgICBpbnB1dD8uZm9jdXMoKVxyXG4gICAgfSksXHJcbiAgKVxyXG4gIGRvY3VtZW50LmFkZEV2ZW50TGlzdGVuZXIoJ21vdXNlb3V0Jywgb25Nb3VzZU91dClcclxuICBkb2N1bWVudC5hZGRFdmVudExpc3RlbmVyKCdwb2ludGVybW92ZScsIG9uUG9pbnRlck1vdmUpXHJcbiAgLy8g5LyR55ygL+aBouWkjeWQjiAzMCDnp5Llrprml7blmajlj6/og73liJrplJnov4fot6jml6XvvIzlm57mnaXml7bnq4vliLvlr7nkuIDmrKHooajvvIjmnKzmrKHmm7TmlrDkv67lpI3pobnvvIlcclxuICBkb2N1bWVudC5hZGRFdmVudExpc3RlbmVyKCd2aXNpYmlsaXR5Y2hhbmdlJywgKCkgPT4ge1xyXG4gICAgaWYgKGRvY3VtZW50LnZpc2liaWxpdHlTdGF0ZSAhPT0gJ3Zpc2libGUnKSByZXR1cm5cclxuICAgIGNvbnN0IGxhYmVsID0gZGF0ZUxhYmVsKClcclxuICAgIGlmIChsYWJlbCAhPT0gZGF0ZS52YWx1ZSkge1xyXG4gICAgICBkYXRlLnZhbHVlID0gbGFiZWxcclxuICAgICAgaWYgKHJlYWR5LnZhbHVlKSB0b2Rvcy5sb2FkKClcclxuICAgIH1cclxuICB9KVxyXG4gIHNjaGVkdWxlT3ZlcmR1ZUFzaygpXHJcbiAgcmVtaW5kZXJUaW1lciA9IHdpbmRvdy5zZXRJbnRlcnZhbChyZW1pbmRlclRpY2ssIDYwXzAwMClcclxuICB2b2lkIHJlbWluZGVyVGljaygpXHJcbn0pXHJcblxyXG4vKipcclxuICog4oCc5q+P5aSp6K+i6Zeu4oCd77yIRi0wNu+8ie+8muaJk+W8gOmdouadv+aXtuavj+WkqeW8ueS4gOasoe+8jOmXruWujO+8iOaIluWFs+aOie+8ieW9k+WkqeS4jeWGjemXru+8jOmHjeW8gOi9r+S7tuS5n+S4gOagt+OAglxyXG4gKiDmnInlhbbku5bmj5DphpLmiJblvLnnqpfml7bkvJrnqI3lkI7lho3pl67jgIJcclxuICovXHJcbmZ1bmN0aW9uIHNjaGVkdWxlT3ZlcmR1ZUFzaygpIHtcclxuICB3aW5kb3cuY2xlYXJUaW1lb3V0KGFza1RpbWVyKVxyXG4gIGFza1RpbWVyID0gd2luZG93LnNldFRpbWVvdXQoYXN5bmMgKCkgPT4ge1xyXG4gICAgY29uc3QgY3VycmVudCA9IHNldHRpbmdzLmN1cnJlbnRcclxuICAgIGlmICghY3VycmVudCB8fCBjdXJyZW50Lm92ZXJkdWVNb2RlICE9PSAnYXNrJykgcmV0dXJuXHJcbiAgICBjb25zdCB0b2RheSA9IHRvZGF5U3RyaW5nKClcclxuICAgIGlmIChjdXJyZW50Lm92ZXJkdWVBc2tlZE9uID09PSB0b2RheSkgcmV0dXJuXHJcbiAgICAvLyDliKvnmoTlvLnnqpfmiJblvLnlsYLlvIDnnYDlsLHnqI3lkI7lho3pl65cclxuICAgIGlmIChkb2N1bWVudC5xdWVyeVNlbGVjdG9yKCcuZGlhbG9nLCAucG9wb3ZlciwgLm1lbnUsIC5saXN0LWRpYWxvZycpKSB7XHJcbiAgICAgIGFza1RpbWVyID0gd2luZG93LnNldFRpbWVvdXQoc2NoZWR1bGVPdmVyZHVlQXNrLCA0MDAwKVxyXG4gICAgICByZXR1cm5cclxuICAgIH1cclxuICAgIGNvbnN0IHRhc2tzID0gYXdhaXQgYXBpLnRvZG9zLm92ZXJkdWVBc2soKVxyXG4gICAgaWYgKCF0YXNrcy5sZW5ndGgpIHJldHVyblxyXG4gICAgLy8g5by55Ye65p2l5bCx566X6Zeu6L+H5LqG77ya5YWz5o6J5ZCO5b2T5aSp5LiN5YaN6ZeuXHJcbiAgICBhd2FpdCBzZXR0aW5ncy5wYXRjaCh7IG92ZXJkdWVBc2tlZE9uOiB0b2RheSB9KVxyXG4gICAgb3ZlcmR1ZUFzay52YWx1ZSA9IHRydWVcclxuICB9LCAxMjAwKVxyXG59XHJcblxyXG5hc3luYyBmdW5jdGlvbiBjbG9zZU92ZXJkdWVBc2soKSB7XHJcbiAgb3ZlcmR1ZUFzay52YWx1ZSA9IGZhbHNlXHJcbiAgYXdhaXQgdG9kb3MubG9hZCgpXHJcbn1cclxuXHJcbm9uVW5tb3VudGVkKCgpID0+IHtcclxuICB3aW5kb3cucmVtb3ZlRXZlbnRMaXN0ZW5lcigna2V5ZG93bicsIG9uQXBwS2V5ZG93bilcclxuICB3aW5kb3cuY2xlYXJJbnRlcnZhbChjbG9jaylcclxuICB3aW5kb3cuY2xlYXJUaW1lb3V0KGNvbGxhcHNlVGltZXIpXHJcbiAgd2luZG93LmNsZWFyVGltZW91dChhc2tUaW1lcilcclxuICB3aW5kb3cuY2xlYXJJbnRlcnZhbChyZW1pbmRlclRpbWVyKVxyXG4gIHVubGlzdGVuZXJzLmZvckVhY2goKHVubGlzdGVuKSA9PiB1bmxpc3RlbigpKVxyXG4gIGRvY3VtZW50LnJlbW92ZUV2ZW50TGlzdGVuZXIoJ21vdXNlb3V0Jywgb25Nb3VzZU91dClcclxuICBkb2N1bWVudC5yZW1vdmVFdmVudExpc3RlbmVyKCdwb2ludGVybW92ZScsIG9uUG9pbnRlck1vdmUpXHJcbn0pXHJcblxyXG4vLyDliLDngrnmj5DphpLnmoTova7or6LvvIhSLTAz77yJ77ya5q+P5YiG6ZKf6Zeu5LiA5qyh77yb57O757uf6YCa55+l5byA552A5LiU5LiN5Zyo5Yu/5omw5pe25q615bCx5Y+R5LiA5p2h77ybXHJcbi8vIOinkuagh+aVsOWtl+i3n+edgOW+heWkhOeQhuaPkOmGkuaVsOi1sOOAguacrOi9ruS8muivnemHjOWPkei/h+eahOS4jeWGjemHjeWkjeWPkeOAglxyXG5jb25zdCBub3RpZmllZFJlbWluZGVycyA9IG5ldyBTZXQ8c3RyaW5nPigpXHJcbmxldCByZW1pbmRlclRpbWVyOiBudW1iZXIgfCB1bmRlZmluZWRcclxuXHJcbmZ1bmN0aW9uIGluRG5kKG5vdzogRGF0ZSwgc3RhcnQ6IHN0cmluZywgZW5kOiBzdHJpbmcpOiBib29sZWFuIHtcclxuICBjb25zdCBtaW51dGVzID0gbm93LmdldEhvdXJzKCkgKiA2MCArIG5vdy5nZXRNaW51dGVzKClcclxuICBjb25zdCB0b01pbnV0ZXMgPSAodDogc3RyaW5nKSA9PiB7XHJcbiAgICBjb25zdCBbaCwgbV0gPSB0LnNwbGl0KCc6JykubWFwKE51bWJlcilcclxuICAgIHJldHVybiAoaCB8fCAwKSAqIDYwICsgKG0gfHwgMClcclxuICB9XHJcbiAgY29uc3QgcyA9IHRvTWludXRlcyhzdGFydClcclxuICBjb25zdCBlID0gdG9NaW51dGVzKGVuZClcclxuICByZXR1cm4gcyA8PSBlID8gbWludXRlcyA+PSBzICYmIG1pbnV0ZXMgPCBlIDogbWludXRlcyA+PSBzIHx8IG1pbnV0ZXMgPCBlXHJcbn1cclxuXHJcbmFzeW5jIGZ1bmN0aW9uIHJlbWluZGVyVGljaygpIHtcclxuICB0cnkge1xyXG4gICAgY29uc3QgZHVlID0gYXdhaXQgaW52b2tlTGlzdFJlbWluZGVycygpXHJcbiAgICBjb25zdCBjZmcgPSBzZXR0aW5ncy5jdXJyZW50XHJcbiAgICB1aS5iYWRnZSA9IGR1ZS5sZW5ndGhcclxuICAgIGlmICghY2ZnPy5ub3RpZnlTeXN0ZW0gfHwgIWR1ZS5sZW5ndGgpIHJldHVyblxyXG4gICAgY29uc3Qgbm93ID0gbmV3IERhdGUoKVxyXG4gICAgaWYgKGluRG5kKG5vdywgY2ZnLmRuZFN0YXJ0ID8/ICcyMjowMCcsIGNmZy5kbmRFbmQgPz8gJzA4OjAwJykpIHJldHVyblxyXG4gICAgLy8g6KGl5Y+R77yISS0wNe+8ie+8muWPquihpeW9k+WkqeeahO+8jOW+gOaXpeeahOS4jeWPkemAmuefpVxyXG4gICAgY29uc3QgdG9kYXkgPSBuZXcgRGF0ZSgpLnRvSVNPU3RyaW5nKCkuc2xpY2UoMCwgMTApXHJcbiAgICBjb25zdCBmcmVzaCA9IGR1ZS5maWx0ZXIoKHQpID0+ICFub3RpZmllZFJlbWluZGVycy5oYXModC5pZCkgJiYgKHQucmVtaW5kQXQgPz8gJycpLnNsaWNlKDAsIDEwKSA9PT0gdG9kYXkpXHJcbiAgICBpZiAoIWZyZXNoLmxlbmd0aCkgcmV0dXJuXHJcbiAgICBjb25zdCB7IGlzUGVybWlzc2lvbkdyYW50ZWQsIHJlcXVlc3RQZXJtaXNzaW9uLCBzZW5kTm90aWZpY2F0aW9uIH0gPSBhd2FpdCBpbXBvcnQoJ0B0YXVyaS1hcHBzL3BsdWdpbi1ub3RpZmljYXRpb24nKVxyXG4gICAgbGV0IGdyYW50ZWQgPSBhd2FpdCBpc1Blcm1pc3Npb25HcmFudGVkKClcclxuICAgIGlmICghZ3JhbnRlZCkgZ3JhbnRlZCA9IChhd2FpdCByZXF1ZXN0UGVybWlzc2lvbigpKSA9PT0gJ2dyYW50ZWQnXHJcbiAgICBpZiAoIWdyYW50ZWQpIHJldHVyblxyXG4gICAgZm9yIChjb25zdCB0IG9mIGZyZXNoKSB7XHJcbiAgICAgIG5vdGlmaWVkUmVtaW5kZXJzLmFkZCh0LmlkKVxyXG4gICAgICBzZW5kTm90aWZpY2F0aW9uKHsgdGl0bGU6ICdMaXRlRG8g5o+Q6YaSJywgYm9keTogdC50aXRsZSB9KVxyXG4gICAgICBwbGF5UmVtaW5kU291bmQoc2V0dGluZ3MuY3VycmVudD8ucmVtaW5kU291bmQgfHwgJ3JpbmctZGVmYXVsdCcpXHJcbiAgICB9XHJcbiAgfSBjYXRjaCB7XHJcbiAgICAvLyDlj5bkuI3liLDlsLHkuIvova7lho3or5VcclxuICB9XHJcbn1cclxuXHJcbi8vIOW6lOeUqOWGheW/q+aNt+mUru+8iOi+k+WFpeahhi/lr4zmlofmnKzljLrln5/kuI3mjqXnrqHvvInvvJpuIOaWsOW7uuOAgS8g6IGa54Sm6L6T5YWl44CBMS8yLzMvNCDliIfop4blm77jgIF0IOWbnuS7iuWkqeOAgWMg5pel5Y6G44CBcSDmo4DntKLlr7zlh7pcclxuZnVuY3Rpb24gaXNUeXBpbmdUYXJnZXQoZWw6IEV2ZW50VGFyZ2V0IHwgbnVsbCk6IGJvb2xlYW4ge1xyXG4gIGNvbnN0IHQgPSBlbCBhcyBIVE1MRWxlbWVudCB8IG51bGxcclxuICBpZiAoIXQpIHJldHVybiBmYWxzZVxyXG4gIGNvbnN0IHRhZyA9IHQudGFnTmFtZVxyXG4gIHJldHVybiB0YWcgPT09ICdJTlBVVCcgfHwgdGFnID09PSAnVEVYVEFSRUEnIHx8IHRhZyA9PT0gJ1NFTEVDVCcgfHwgdC5pc0NvbnRlbnRFZGl0YWJsZVxyXG59XHJcblxyXG5mdW5jdGlvbiBvbkFwcEtleWRvd24oZXZlbnQ6IEtleWJvYXJkRXZlbnQpIHtcclxuICBpZiAoZXZlbnQuY3RybEtleSB8fCBldmVudC5tZXRhS2V5IHx8IGV2ZW50LmFsdEtleSB8fCBldmVudC5yZXBlYXQpIHJldHVyblxyXG4gIGlmIChpc1R5cGluZ1RhcmdldChldmVudC50YXJnZXQpKSByZXR1cm5cclxuICBjb25zdCBrZXkgPSBldmVudC5rZXlcclxuICBpZiAoa2V5ID09PSAnbicgfHwga2V5ID09PSAnTicgfHwga2V5ID09PSAnLycpIHtcclxuICAgIGV2ZW50LnByZXZlbnREZWZhdWx0KClcclxuICAgIGRvY3VtZW50LnF1ZXJ5U2VsZWN0b3IoJy5xdWlja2FkZCAuaW5wdXQnKT8uZm9jdXMoKVxyXG4gICAgcmV0dXJuXHJcbiAgfVxyXG4gIGNvbnN0IHZpZXdLZXlzOiBSZWNvcmQ8c3RyaW5nLCAndG9kYXknIHwgJ3dlZWsnIHwgJ21vbnRoJyB8ICd1bnNjaGVkdWxlZCc+ID0geyAnMSc6ICd0b2RheScsICcyJzogJ3dlZWsnLCAnMyc6ICdtb250aCcsICc0JzogJ3Vuc2NoZWR1bGVkJyB9XHJcbiAgaWYgKHZpZXdLZXlzW2tleV0pIHtcclxuICAgIGV2ZW50LnByZXZlbnREZWZhdWx0KClcclxuICAgIHRvZG9zLm9wZW4odmlld0tleXNba2V5XSlcclxuICAgIHJldHVyblxyXG4gIH1cclxuICBpZiAoa2V5ID09PSAndCcgfHwga2V5ID09PSAnVCcpIHtcclxuICAgIGV2ZW50LnByZXZlbnREZWZhdWx0KClcclxuICAgIHRvZG9zLm9wZW4oJ3RvZGF5JylcclxuICAgIHJldHVyblxyXG4gIH1cclxuICBpZiAoa2V5ID09PSAnYycgfHwga2V5ID09PSAnQycpIHtcclxuICAgIGV2ZW50LnByZXZlbnREZWZhdWx0KClcclxuICAgIHZvaWQgYXBpLmNhbGVuZGFyLnRvZ2dsZSgpXHJcbiAgICByZXR1cm5cclxuICB9XHJcbiAgaWYgKGtleSA9PT0gJ3EnIHx8IGtleSA9PT0gJ1EnKSB7XHJcbiAgICBldmVudC5wcmV2ZW50RGVmYXVsdCgpXHJcbiAgICB2b2lkIGFwaS5zZWFyY2hFeHBvcnQub3BlbigpXHJcbiAgfVxyXG59XHJcblxyXG5mdW5jdGlvbiBpbnZva2VMaXN0UmVtaW5kZXJzKCkge1xyXG4gIHJldHVybiBhcGkudG9kb3MucmVtaW5kZXJzRHVlKClcclxufVxyXG5cclxuLy8gcmFpbC3liqDkuIrpobXnrb7moI/nmoTkvY3nva7vvIjlt6bjgIHlj7PjgIHpobbvvInvvJvmlLbotbfml7bnlZnnmb3pg73lvZLpm7bvvJvotLTkvY/lsY/luZXovrnnvJjml7bpnaDovrnnmoTpgqPkuIDkvqfkuI3nlZnnmb1cclxuY29uc3Qgc2hlbGxDbGFzcyA9IGNvbXB1dGVkKCgpID0+IFtcclxuICBgcmFpbC0ke2RvY2sucmFpbFBvc2l0aW9ufWAsXHJcbiAgeyBjb2xsYXBzZWQ6IGRvY2suY29sbGFwc2VkLCAnYXQtZWRnZSc6IGRvY2suZG9ja2VkIH0sXHJcbl0pXHJcbjwvc2NyaXB0PlxyXG5cclxuPHRlbXBsYXRlPlxyXG4gIDxkaXYgdi1pZj1cImZhaWx1cmVcIiBjbGFzcz1cInN0YXJ0dXAtZXJyb3JcIj5cclxuICAgIDxwPkxpdGVEbyDlkK/liqjml7bpgYfliLDpl67popjvvJo8L3A+XHJcbiAgICA8cD57eyBmYWlsdXJlIH19PC9wPlxyXG4gIDwvZGl2PlxyXG5cclxuICA8ZGl2IHYtZWxzZSB2LWNsb2FrIGNsYXNzPVwic2hlbGxcIiA6Y2xhc3M9XCJzaGVsbENsYXNzXCIgOnN0eWxlPVwiZG9jay5zaGVsbFN0eWxlXCI+XHJcbiAgICA8U2lkZVJhaWwgY2xhc3M9XCJyYWlsXCIgOnNpZGU9XCJkb2NrLnJhaWxQb3NpdGlvblwiIDpmbG9hdGluZz1cIiFkb2NrLmRvY2tlZFwiIC8+XHJcblxyXG4gICAgPHNlY3Rpb24gY2xhc3M9XCJwYW5lbFwiPlxyXG4gICAgICA8VG9wQmFyIDpkYXRlPVwiZGF0ZVwiIC8+XHJcbiAgICAgIDxkaXYgY2xhc3M9XCJjb250ZW50XCI+XHJcbiAgICAgICAgPHRlbXBsYXRlIHYtaWY9XCJ1aS5ub3RlSWRcIj5cclxuICAgICAgICAgIDxOb3RlRG9jdW1lbnQgOm5vdGUtaWQ9XCJ1aS5ub3RlSWRcIiBAY2xvc2U9XCJ1aS5ub3RlSWQgPSBudWxsXCIgQG9wZW4td2luZG93PVwiYXBpLm5vdGVzLm9wZW5XaW5kb3codWkubm90ZUlkISlcIiAvPlxyXG4gICAgICAgIDwvdGVtcGxhdGU+XHJcbiAgICAgICAgPHRlbXBsYXRlIHYtZWxzZS1pZj1cInVpLmxpYnJhcnlcIj5cclxuICAgICAgICAgIDxOb3RlTGlicmFyeSAvPlxyXG4gICAgICAgIDwvdGVtcGxhdGU+XHJcbiAgICAgICAgPHRlbXBsYXRlIHYtZWxzZT5cclxuICAgICAgICA8TWFpbk5hdiB2LWlmPVwidG9kb3MudmlldyAhPT0gJ3F1YWRyYW50J1wiIC8+XHJcbiAgICAgICAgPFF1YWRyYW50VmlldyB2LWlmPVwidG9kb3MudmlldyA9PT0gJ3F1YWRyYW50J1wiIC8+XHJcbiAgICAgICAgPHRlbXBsYXRlIHYtZWxzZS1pZj1cInRvZG9zLnZpZXcgPT09ICd0cmFzaCdcIj5cclxuICAgICAgICAgIDxUcmFzaFZpZXcgLz5cclxuICAgICAgICA8L3RlbXBsYXRlPlxyXG4gICAgICAgIDxXZWVrQm9hcmQgdi1lbHNlLWlmPVwidG9kb3MudmlldyA9PT0gJ3dlZWsnXCIgLz5cclxuICAgICAgICA8TW9udGhCb2FyZCB2LWVsc2UtaWY9XCJ0b2Rvcy52aWV3ID09PSAnbW9udGgnXCIgLz5cclxuICAgICAgICA8dGVtcGxhdGUgdi1lbHNlPlxyXG4gICAgICAgICAgPFF1aWNrQWRkIHYtaWY9XCJyZWFkeVwiIC8+XHJcbiAgICAgICAgICA8VG9kb0xpc3QgLz5cclxuICAgICAgICA8L3RlbXBsYXRlPlxyXG4gICAgICAgIDwvdGVtcGxhdGU+XHJcbiAgICAgIDwvZGl2PlxyXG4gICAgPC9zZWN0aW9uPlxyXG4gIDwvZGl2PlxyXG5cclxuICA8Q29udGV4dE1lbnUgLz5cclxuICA8Q29uZmlybURpYWxvZyAvPlxyXG4gIDxUb2RvRWRpdERpYWxvZyB2LWlmPVwidWkuZWRpdG9yXCIgOnRvZG89XCJ1aS5lZGl0b3IudG9kb1wiIDpwYXJlbnQtaWQ9XCJ1aS5lZGl0b3IucGFyZW50SWRcIiBAY2xvc2U9XCJ1aS5jbG9zZUVkaXRvcigpXCIgLz5cclxuICA8T3ZlcmR1ZUFza0RpYWxvZyB2LWlmPVwib3ZlcmR1ZUFza1wiIEBjbG9zZT1cImNsb3NlT3ZlcmR1ZUFza1wiIC8+XHJcbiAgPENvbXBsZXRpb25BbmltIHYtaWY9XCJ1aS5jb21wbGV0aW9uXCIgOmFuaW09XCJzZXR0aW5ncy5jdXJyZW50Py5jb21wbGV0aW9uQW5pbSB8fCAnY2F0J1wiIDp0b2RvLWlkPVwidWkuY29tcGxldGlvbi50b2RvSWRcIiBAZG9uZT1cInVpLmNvbXBsZXRpb24gPSBudWxsXCIgLz5cclxuICA8VG9hc3QgLz5cclxuPC90ZW1wbGF0ZT5cclxuXHJcbjxzdHlsZSBzY29wZWQ+XHJcbi8qIOWkluWjs++8mueql+WPo+avlOmdouadv+Wkp+S4gOWciOOAgumhtumDqOeVmSA444CB5bqV6YOo55WZIDjjgIHlj7PkvqfnlZkgMyDlg4/ntKDvvIjlkIzljp/niYjvvInvvIxcclxuICAg6Z2i5p2/5ZKM6aG1562+5qCP5ZCR5LiK6aG25Yiw56qX5Y+j6aG26YOo44CC5pS26LW35ZCO6L+Z5Lqb55WZ55m96YO95pivIDDjgIIgKi9cclxuLnNoZWxsIHtcclxuICAtLXdpbi10b3A6IGNhbGMoOHB4ICogdmFyKC0tc2NhbGUpKTtcclxuICAtLXdpbi1yaWdodDogY2FsYygzcHggKiB2YXIoLS1zY2FsZSkpO1xyXG4gIC0td2luLWJvdHRvbTogY2FsYyg4cHggKiB2YXIoLS1zY2FsZSkpO1xyXG4gIGRpc3BsYXk6IGdyaWQ7XHJcbiAgaGVpZ2h0OiAxMDAlO1xyXG4gIHBhZGRpbmc6IHZhcigtLXdpbi10b3ApIHZhcigtLXdpbi1yaWdodCkgdmFyKC0td2luLWJvdHRvbSkgMDtcclxuICBncmlkLXRlbXBsYXRlLWNvbHVtbnM6IHZhcigtLXJhaWwtdykgbWlubWF4KDAsIDFmcik7XHJcbn1cclxuXHJcbi8qIOi0tOWPs+i+uee8mO+8iOmhteetvuagj+WcqOmdouadv+W3pui+ue+8ie+8mumdouadv+i0tOS9j+Wxj+W5leWPs+i+uee8mOaXtu+8jOWPs+S+p+S4jeeVmeeZvSAqL1xyXG4uc2hlbGwucmFpbC1sZWZ0LmF0LWVkZ2Uge1xyXG4gIC0td2luLXJpZ2h0OiAwcHg7XHJcbn1cclxuXHJcbi8qIOi0tOW3pui+uee8mO+8mumhteetvuagj+WcqOmdouadv+WPs+i+ue+8jOS4pOWIl+WvueiwgyAqL1xyXG4uc2hlbGwucmFpbC1yaWdodCB7XHJcbiAgZ3JpZC10ZW1wbGF0ZS1jb2x1bW5zOiBtaW5tYXgoMCwgMWZyKSB2YXIoLS1yYWlsLXcpO1xyXG59XHJcblxyXG4vKiDotLTpobbovrnnvJjvvJrpobXnrb7moI/mqKrnnYDmjpLlnKjpnaLmnb/kuIrmlrnvvIznqpflj6PnmoTpobbpg6jlkozlj7PkvqfkuI3nlZnnmb0gKi9cclxuLnNoZWxsLnJhaWwtdG9wIHtcclxuICAtLXdpbi10b3A6IDBweDtcclxuICAtLXdpbi1yaWdodDogMHB4O1xyXG4gIGdyaWQtdGVtcGxhdGUtY29sdW1uczogbWlubWF4KDAsIDFmcik7XHJcbiAgZ3JpZC10ZW1wbGF0ZS1yb3dzOiB2YXIoLS1yYWlsLWgpIG1pbm1heCgwLCAxZnIpO1xyXG59XHJcblxyXG4uc2hlbGwuY29sbGFwc2VkIHtcclxuICAtLXdpbi10b3A6IDBweDtcclxuICAtLXdpbi1yaWdodDogMHB4O1xyXG4gIC0td2luLWJvdHRvbTogMHB4O1xyXG59XHJcblxyXG4vKiDooYzlkozliJfpg73lhpnmrbvjgILlj6rlhpnliJfnmoTor53vvIzpobXnrb7moI/lnKjlj7Pkvqfml7bnvZHmoLzkvJroh6rliqjmiorpnaLmnb/mjpLliLDkuIvkuIDooYzjgIIgKi9cclxuLnJhaWwge1xyXG4gIGdyaWQtY29sdW1uOiAxO1xyXG4gIGdyaWQtcm93OiAxO1xyXG4gIG1pbi1oZWlnaHQ6IDA7XHJcbn1cclxuXHJcbi5zaGVsbC5yYWlsLXJpZ2h0IC5yYWlsIHtcclxuICBncmlkLWNvbHVtbjogMjtcclxufVxyXG5cclxuLnBhbmVsIHtcclxuICBkaXNwbGF5OiBmbGV4O1xyXG4gIGZsZXgtZGlyZWN0aW9uOiBjb2x1bW47XHJcbiAgZ3JpZC1jb2x1bW46IDI7XHJcbiAgZ3JpZC1yb3c6IDE7XHJcbiAgbWluLXdpZHRoOiAwO1xyXG4gIG1pbi1oZWlnaHQ6IDA7XHJcbiAgb3ZlcmZsb3c6IGhpZGRlbjtcclxuICAvKiDlkJHkuIrpobbliLDnqpflj6Ppobbpg6jvvIzlpJrlh7rmnaXnmoTov5nkuIDmrrXliLfmoIfpopjmoI/nmoTlupXoibIgKi9cclxuICBtYXJnaW4tdG9wOiBjYWxjKC0xICogdmFyKC0td2luLXRvcCkpO1xyXG4gIGhlaWdodDogY2FsYygxMDAlICsgdmFyKC0td2luLXRvcCkpO1xyXG4gIHBhZGRpbmctdG9wOiB2YXIoLS13aW4tdG9wKTtcclxuICAvKiDmj4/ovrnpopzoibLljYrpgI/mmI7ml7bkvJrmjaLvvIjop4EgYmFzZS5jc3Mg55qEIC0tcGFuZWwtYm9yZGVy77yJICovXHJcbiAgYm9yZGVyOiAxcHggc29saWQgdmFyKC0tcGFuZWwtYm9yZGVyKTtcclxuICBib3JkZXItcmFkaXVzOiB2YXIoLS1yLXBhbmVsKTtcclxuICAvKiDmjInlnIbop5Loo4HliIfjgILlroPkvJrmiorkuIvpnaLov5nlnIjpmLTlvbHoo4HmjonvvIzljp/niYjkuZ/mmK/ov5nmoLflhpnnmoQgKi9cclxuICBjbGlwLXBhdGg6IGluc2V0KDAgcm91bmQgdmFyKC0tci1wYW5lbCkpO1xyXG4gIGJveC1zaGFkb3c6IDAgY2FsYyg2cHggKiB2YXIoLS1zY2FsZSkpIGNhbGMoMThweCAqIHZhcigtLXNjYWxlKSkgdmFyKC0tc2hhZG93KTtcclxuICBiYWNrZ3JvdW5kOiBsaW5lYXItZ3JhZGllbnQoXHJcbiAgICB0byBib3R0b20sXHJcbiAgICB2YXIoLS1zdXJmYWNlLXRpdGxlKSAwIGNhbGModmFyKC0tdG9wYmFyLWgpICsgdmFyKC0td2luLXRvcCkpLFxyXG4gICAgdmFyKC0tc3VyZmFjZS1wYW5lbCkgMFxyXG4gICk7XHJcbn1cclxuXHJcbi5zaGVsbC5yYWlsLXJpZ2h0IC5wYW5lbCB7XHJcbiAgZ3JpZC1jb2x1bW46IDE7XHJcbn1cclxuXHJcbi8qIOi0tOmhtuaXtumdouadv+WcqOmhteetvuagj+S4i+mdou+8jOS4jeWGjeWQkeS4iumhtiAqL1xyXG4uc2hlbGwucmFpbC10b3AgLnBhbmVsIHtcclxuICBncmlkLWNvbHVtbjogMTtcclxuICBncmlkLXJvdzogMjtcclxuICBtYXJnaW4tdG9wOiAwO1xyXG4gIGhlaWdodDogMTAwJTtcclxuICBwYWRkaW5nLXRvcDogMDtcclxufVxyXG5cclxuLyog5pS26LW35pe26Z2i5p2/5Zyo56qX5Y+j5aSW6Z2i77yM5Yir6K6p5a6D5ZON5bqU6byg5qCHICovXHJcbi5zaGVsbC5jb2xsYXBzZWQgLnBhbmVsIHtcclxuICB2aXNpYmlsaXR5OiBoaWRkZW47XHJcbn1cclxuXHJcbi5jb250ZW50IHtcclxuICBkaXNwbGF5OiBmbGV4O1xyXG4gIGZsZXg6IDE7XHJcbiAgZmxleC1kaXJlY3Rpb246IGNvbHVtbjtcclxuICBtaW4taGVpZ2h0OiAwO1xyXG59XHJcblxyXG4uc3RhcnR1cC1lcnJvciB7XHJcbiAgcGFkZGluZzogMjRweDtcclxuICBjb2xvcjogdmFyKC0tdGV4dC0xKTtcclxuICBiYWNrZ3JvdW5kOiB2YXIoLS1zdXJmYWNlLXBhbmVsKTtcclxuICBib3JkZXItcmFkaXVzOiB2YXIoLS1yLXBhbmVsKTtcclxuICAtd2Via2l0LXVzZXItc2VsZWN0OiB0ZXh0O1xyXG4gIHVzZXItc2VsZWN0OiB0ZXh0O1xyXG59XHJcbjwvc3R5bGU+XHJcbiJdLCJmaWxlIjoiRDovWkNvZGVEYXRhLy56Y29kZS93b3Jrc3BhY2UvMTc5NTQ4NDA0NTA4OC1jYjY3ZDM5YS02ZmNiLTRlNzktYjg2OC0yY2JkNzI5N2U4NzIvbGl0ZWRvL3NyYy9BcHAudnVlIn0=