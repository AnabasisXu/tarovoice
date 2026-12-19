// Generated from shared/rewrite-presets.json via windows/scripts/sync-assets.py.
// Do not edit by hand.
import Foundation

enum RewritePresetsData {
    static let json = #"""
{
  "version": 1,
  "testSample": {
    "scene": "general",
    "input": "那个，嗯，我想一下啊，我们下周三下午三点，不对不对，改到周四下午四点半吧，在三楼大会议室开一个那个产品评审会。然后大家记得提前把预算表发给我，大概十五万左右，不然的话到时候讨论不完。第一是看核心功能，第二是确认上线时间，嗯，就这样。",
    "expectedHint": "约 110 字口语，包含口水词、改口、中文数字、习惯用语与分点"
  },
  "presets": [
    {
      "id": "deepseek",
      "group": "online",
      "title": "DeepSeek",
      "shortTitle": "DeepSeek",
      "subtitle": "deepseek-flash，性价比高，已默认关闭深度思考",
      "isLocal": false,
      "endpoint": "https://api.deepseek.com/chat/completions",
      "defaultModel": "deepseek-flash",
      "suggestedModels": [
        "deepseek-flash",
        "deepseek-v4-pro"
      ],
      "envVar": "DEEPSEEK_API_KEY",
      "reusableASRMode": null,
      "consoleURL": "https://platform.deepseek.com/api_keys",
      "consoleLabel": "获取 DeepSeek Key",
      "bodyPatch": {
        "thinking": {
          "type": "disabled"
        }
      },
      "modelOverrides": {},
      "probe": null
    },
    {
      "id": "aliyunQwen",
      "group": "online",
      "title": "通义千问 · 百炼",
      "shortTitle": "通义千问",
      "subtitle": "qwen3.8-flash，国内直连快，可一键复用阿里 ASR Key",
      "isLocal": false,
      "endpoint": "https://dashscope.aliyuncs.com/compatible-mode/v1/chat/completions",
      "defaultModel": "qwen3.8-flash",
      "suggestedModels": [
        "qwen3.8-flash",
        "qwen-flash",
        "qwen-plus"
      ],
      "modelNote": "默认推荐最新一代 qwen3.8-flash；如需更快更省钱，可选旧代纯文本模型 qwen-flash（Qwen 3，2025-07-28）；qwen-plus 适合长段复杂整理。",
      "envVar": "DASHSCOPE_API_KEY",
      "reusableASRMode": "aliyunQwen",
      "consoleURL": "https://bailian.console.aliyun.com/cn-beijing/model/settings/api-key",
      "consoleLabel": "获取百炼 Key",
      "bodyPatch": {
        "enable_thinking": false
      },
      "modelOverrides": {},
      "probe": null
    },
    {
      "id": "volcengineDoubao",
      "group": "online",
      "title": "豆包 · 火山方舟",
      "shortTitle": "豆包",
      "subtitle": "需先在火山方舟开通模型；方舟 Key 与豆包语音不通用",
      "isLocal": false,
      "endpoint": "https://ark.cn-beijing.volces.com/api/v3/chat/completions",
      "defaultModel": "doubao-seed-2-1-lite-260915",
      "suggestedModels": [
        "doubao-seed-2-1-lite-260915",
        "doubao-seed-1-6-flash-250615"
      ],
      "envVar": "ARK_API_KEY",
      "reusableASRMode": null,
      "consoleURL": "https://console.volcengine.com/ark/region:ark+cn-beijing/apiKey",
      "consoleLabel": "获取方舟 Key",
      "bodyPatch": {
        "thinking": {
          "type": "disabled"
        }
      },
      "modelOverrides": {},
      "probe": null
    },
    {
      "id": "googleGemini",
      "group": "online",
      "title": "Google Gemini",
      "shortTitle": "Gemini",
      "subtitle": "gemini-3.5-flash-lite，中英混排自然，可复用 Gemini ASR Key",
      "isLocal": false,
      "endpoint": "https://generativelanguage.googleapis.com/v1beta/openai/chat/completions",
      "defaultModel": "gemini-3.5-flash-lite",
      "suggestedModels": [
        "gemini-3.5-flash-lite",
        "gemini-4-helium"
      ],
      "modelNote": "默认推荐 gemini-3.5-flash-lite：目前唯一支持最低思考档（minimal）且 1 秒内返回的模型，最适合语音实时润色。可选 gemini-4-helium 质量更细，但强制思考（最低 low）约需 5–6 秒，直出时会先出规则版再提示切换。未默认选更新的 3.7/3.8-flash 与 4-hydrogen，因暂不支持关闭思考且响应偏慢；2.5-flash-lite 与 4-argon 已不对新用户开放。",
      "envVar": "GEMINI_API_KEY",
      "reusableASRMode": "googleGemini",
      "consoleURL": "https://aistudio.google.com/apikey",
      "consoleLabel": "获取 Gemini Key",
      "bodyPatch": {
        "reasoning_effort": "minimal"
      },
      "modelOverrides": {
        "gemini-3.7-flash": {
          "reasoning_effort": "low"
        },
        "gemini-3.8-flash": {
          "reasoning_effort": "low"
        },
        "gemini-4-hydrogen": {
          "reasoning_effort": "low"
        },
        "gemini-4-helium": {
          "reasoning_effort": "low"
        },
        "gemini-2.5-flash": {
          "reasoning_effort": "none"
        }
      },
      "probe": null
    },
    {
      "id": "openai",
      "group": "online",
      "title": "OpenAI",
      "shortTitle": "OpenAI",
      "subtitle": "gpt-5.6-luna，可复用 OpenAI ASR Key，已默认关闭思考",
      "isLocal": false,
      "endpoint": "https://api.openai.com/v1/chat/completions",
      "defaultModel": "gpt-5.6-luna",
      "suggestedModels": [
        "gpt-5.6-luna",
        "gpt-6-luna"
      ],
      "envVar": "OPENAI_API_KEY",
      "reusableASRMode": "openai",
      "consoleURL": "https://platform.openai.com/api-keys",
      "consoleLabel": "获取 OpenAI Key",
      "bodyPatch": {
        "reasoning_effort": "none"
      },
      "modelOverrides": {},
      "probe": null
    },
    {
      "id": "groq",
      "group": "online",
      "title": "Groq",
      "shortTitle": "Groq",
      "subtitle": "极速推理，可复用 Groq ASR Key（默认最低思考档）",
      "isLocal": false,
      "endpoint": "https://api.groq.com/openai/v1/chat/completions",
      "defaultModel": "openai/gpt-oss-20b",
      "suggestedModels": [
        "openai/gpt-oss-20b",
        "openai/gpt-oss-120b"
      ],
      "envVar": "GROQ_API_KEY",
      "reusableASRMode": "groq",
      "consoleURL": "https://console.groq.com/keys",
      "consoleLabel": "获取 Groq Key",
      "bodyPatch": {
        "reasoning_effort": "low"
      },
      "modelOverrides": {},
      "probe": null
    },
    {
      "id": "ollama",
      "group": "local",
      "title": "Ollama（本机）",
      "shortTitle": "Ollama",
      "subtitle": "免 Key 离线；推荐 4B–9B（高配 Mac 推荐 8B/9B，不推荐 1.5B 以下）",
      "isLocal": true,
      "endpoint": "http://127.0.0.1:11434/v1/chat/completions",
      "defaultModel": "",
      "suggestedModels": [
        "qwen3:8b",
        "qwen3:4b",
        "qwen2.5:7b"
      ],
      "envVar": "",
      "reusableASRMode": null,
      "consoleURL": "https://ollama.com",
      "consoleLabel": "Ollama 官网",
      "bodyPatch": {
        "reasoning_effort": "none"
      },
      "modelOverrides": {},
      "probe": {
        "ports": [
          11434
        ],
        "modelsPath": "/api/tags",
        "modelsFormat": "ollama",
        "keepAlivePath": "/api/generate",
        "keepAlive": "10m"
      }
    },
    {
      "id": "lmStudio",
      "group": "local",
      "title": "LM Studio（本机）",
      "shortTitle": "LM Studio",
      "subtitle": "免 Key 离线；需在 LM Studio 开启 Local Server（默认 1234）",
      "isLocal": true,
      "endpoint": "http://127.0.0.1:1234/v1/chat/completions",
      "defaultModel": "",
      "suggestedModels": [],
      "envVar": "",
      "reusableASRMode": null,
      "consoleURL": "https://lmstudio.ai",
      "consoleLabel": "LM Studio 官网",
      "bodyPatch": {
        "reasoning_effort": "none"
      },
      "modelOverrides": {},
      "probe": {
        "ports": [
          1234
        ],
        "modelsPath": "/v1/models",
        "modelsFormat": "openai",
        "keepAlivePath": null,
        "keepAlive": null
      }
    },
    {
      "id": "llamaCpp",
      "group": "local",
      "title": "llama.cpp（本机）",
      "shortTitle": "llama.cpp",
      "subtitle": "免 Key 离线；自动探测 8080 与 9931 端口",
      "isLocal": true,
      "endpoint": "http://127.0.0.1:8080/v1/chat/completions",
      "defaultModel": "",
      "suggestedModels": [],
      "envVar": "",
      "reusableASRMode": null,
      "consoleURL": "https://github.com/ggml-org/llama.cpp",
      "consoleLabel": "llama.cpp 项目",
      "bodyPatch": {
        "reasoning_effort": "none"
      },
      "modelOverrides": {},
      "probe": {
        "ports": [
          8080,
          9931
        ],
        "modelsPath": "/v1/models",
        "modelsFormat": "openai",
        "keepAlivePath": null,
        "keepAlive": null
      }
    },
    {
      "id": "mlx",
      "group": "local",
      "title": "MLX（本机）",
      "shortTitle": "MLX",
      "subtitle": "Apple Silicon 免 Key 离线；mlx_lm.server 默认 8080",
      "isLocal": true,
      "endpoint": "http://127.0.0.1:8080/v1/chat/completions",
      "defaultModel": "",
      "suggestedModels": [],
      "envVar": "",
      "reusableASRMode": null,
      "consoleURL": "https://github.com/ml-explore/mlx-lm",
      "consoleLabel": "mlx-lm 项目",
      "bodyPatch": {
        "chat_template_kwargs": {
          "enable_thinking": false
        }
      },
      "modelOverrides": {},
      "probe": {
        "ports": [
          8080
        ],
        "modelsPath": "/v1/models",
        "modelsFormat": "openai",
        "keepAlivePath": null,
        "keepAlive": null
      }
    },
    {
      "id": "custom",
      "group": "custom",
      "title": "自定义兼容接口",
      "shortTitle": "自定义",
      "subtitle": "任意 OpenAI Chat Completions 兼容地址（含本机自建，支持 extraBody）",
      "isLocal": false,
      "endpoint": "",
      "defaultModel": "",
      "suggestedModels": [],
      "envVar": "OPENAI_API_KEY",
      "reusableASRMode": null,
      "consoleURL": null,
      "consoleLabel": null,
      "bodyPatch": {},
      "modelOverrides": {},
      "probe": null
    }
  ]
}
"""#
}
