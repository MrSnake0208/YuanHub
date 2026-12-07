package com.lhs.share.hub.service.inventory

import org.springframework.http.HttpStatus
import org.springframework.web.multipart.MultipartFile
import java.io.ByteArrayOutputStream
import java.io.IOException
import javax.imageio.ImageIO
import javax.imageio.stream.MemoryCacheImageInputStream

/** 校验尺寸后才解码；重新编码只保留像素，公开接口不回传原始上传内容。 */
internal object ItemCatalogIcon {
    private const val SIZE = 100
    private const val MAX_BYTES = 200 * 1024
    private val PNG_HEADER = byteArrayOf(0x89.toByte(), 0x50, 0x4e, 0x47, 0x0d, 0x0a, 0x1a, 0x0a)

    fun read(file: MultipartFile): ByteArray {
        if (file.size > MAX_BYTES) invalid("图标不能超过 200 KB")
        val bytes = file.inputStream.use { it.readNBytes(MAX_BYTES + 1) }
        if (bytes.size > MAX_BYTES) invalid("图标不能超过 200 KB")
        if (!bytes.take(PNG_HEADER.size).toByteArray().contentEquals(PNG_HEADER)) invalid("请选择透明 PNG 图标")
        try {
            MemoryCacheImageInputStream(bytes.inputStream()).use { input ->
                val readers = ImageIO.getImageReaders(input)
                if (!readers.hasNext()) invalid("无法读取 PNG 图标")
                val reader = readers.next()
                try {
                    reader.setInput(input, true, true)
                    if (reader.getWidth(0) != SIZE || reader.getHeight(0) != SIZE) invalid("图标须为 100 × 100 像素")
                    val image = reader.read(0)
                    if (!image.colorModel.hasAlpha()) invalid("图标须包含透明通道")
                    return ByteArrayOutputStream().use { output ->
                        ImageIO.write(image, "png", output)
                        output.toByteArray()
                    }
                } finally {
                    reader.dispose()
                }
            }
        } catch (_: IOException) {
            invalid("无法读取 PNG 图标")
        }
    }

    private fun invalid(message: String): Nothing =
        throw InventoryApiException(HttpStatus.UNPROCESSABLE_ENTITY, "invalid_item_icon", message)
}
