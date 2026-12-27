"""Map known export failures to safe, fixed Chinese messages.

This module deliberately never echoes input text.  The only dynamic value
allowed in an output is a bounded ``code=N`` belonging to a known
``UPSTREAM_*`` token.
"""

import re
from typing import Optional

_FALLBACK_MARKER = "无法获取章节对应的itemIds"
_NO_CONTENT_MARKER = "No content to map due to end-of-input"
_CODE_MIN = -999999
_CODE_MAX = 999999

# Priority order: definite upstream denials/throttles win over the itemIds
# fallback, and the remaining specific failures follow before the fallback.
_UPSTREAM_MESSAGES = (
    ("CHAPTER_DEVICE_LIMIT", "章节设备多次被拒绝，已保留已下载章节，请稍后重试"),
    ("CHAPTER_NO_CONTENT", "上游未返回该章正文，已保留已下载章节，请稍后重试"),
    ("CHAPTER_KEY", "章节密钥刷新失败，已保留已下载章节，请稍后重试"),
    ("CHAPTER_HTTP", "章节接口请求失败，已保留已下载章节，请稍后重试"),
    ("CHAPTER_CLIENT", "本地章节客户端执行失败，已保留已下载章节"),
    ("UPSTREAM_DENIED", "拒绝访问，任务停止，建议检查官方阅读权限"),
    ("UPSTREAM_THROTTLED", "请求过于频繁，请稍后再试"),
    ("UPSTREAM_NO_DATA", "未获取到章节数据"),
    ("UPSTREAM_GZIP", "章节数据解压失败"),
    ("UPSTREAM_LIMIT", "章节响应超过本地大小上限"),
    ("UPSTREAM_EMPTY", "章节内容为空"),
    ("UPSTREAM_FORMAT", "章节数据格式异常"),
    ("UPSTREAM_ERROR", "上游服务发生错误"),
)

_MESSAGES = (
    ("ILLEGAL_ACCESS", "访问被拒绝，任务已停止"),
    (None, "请求过于频繁，请稍后再试"),       # HTTP 429
    (None, "访问被拒绝，任务已停止"),         # HTTP 403
    (None, "章节内容为空，原因未知"),         # no content to map
    (None, "无法获取章节内容标识，请稍后重试"),  # itemIds fallback
)

_HTTP_429 = re.compile(r"\bHTTP\s*429\b", re.IGNORECASE)
_HTTP_403 = re.compile(r"\bHTTP\s*403\b", re.IGNORECASE)
_STATUS_CODE = re.compile(r"(?<!\d)(?:429|403)(?!\d)")


def _token_pattern(token: str, suffix: str = "") -> re.Pattern:
    return re.compile(
        r"(?<![A-Za-z0-9_])" + re.escape(token) + r"(?![A-Za-z0-9_])" + suffix
    )


def _has_token(message: str, token: str) -> bool:
    return _token_pattern(token).search(message) is not None


def _extract_code(message: str, token: str) -> Optional[int]:
    match = _token_pattern(
        token, r"\s+code=(-?[0-9]{1,6})(?![0-9A-Za-z_.])"
    ).search(message)
    if match is None:
        return None
    code = int(match.group(1))
    if _CODE_MIN <= code <= _CODE_MAX:
        return code
    return None


def retry_with_ids(message: str) -> bool:
    """Return True only for the single itemIds fallback, never for real errors."""
    if not isinstance(message, str):
        return False
    if "UPSTREAM_" in message or "ILLEGAL_ACCESS" in message:
        return False
    if _STATUS_CODE.search(message) or _NO_CONTENT_MARKER in message:
        return False
    return _FALLBACK_MARKER in message


def user_message(message: str) -> Optional[str]:
    """Return a fixed, safe Chinese report for known failures, else None."""
    if not isinstance(message, str):
        return None

    for token, text in _UPSTREAM_MESSAGES:
        if _has_token(message, token):
            code = _extract_code(message, token)
            if code is not None:
                return f"{text}（code={code}）"
            return text

    if _has_token(message, "ILLEGAL_ACCESS"):
        return _MESSAGES[0][1]
    if _HTTP_429.search(message):
        return _MESSAGES[1][1]
    if _HTTP_403.search(message):
        return _MESSAGES[2][1]
    if _NO_CONTENT_MARKER in message:
        return _MESSAGES[3][1]

    # Unknown upstream failures are never treated as the itemIds fallback.
    if "UPSTREAM_" in message:
        return None
    if _STATUS_CODE.search(message):
        return None
    if _FALLBACK_MARKER in message:
        return _MESSAGES[4][1]
    return None
