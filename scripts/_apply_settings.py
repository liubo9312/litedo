# 临时脚本：整体重写 SettingsApp.vue 为行式布局。用完即删。
import io

CONTENT = io.open('scripts/_settings_new.vue', encoding='utf-8').read()
io.open('src/settings/SettingsApp.vue', 'w', encoding='utf-8', newline='
').write(CONTENT)
print('SettingsApp rewritten:', len(CONTENT), 'bytes')
