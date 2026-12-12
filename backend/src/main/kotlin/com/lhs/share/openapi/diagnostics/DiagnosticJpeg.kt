package com.lhs.share.openapi.diagnostics

import org.springframework.http.HttpStatus
import java.awt.image.BufferedImage
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import javax.imageio.ImageIO
import javax.imageio.stream.MemoryCacheImageInputStream
import javax.imageio.stream.MemoryCacheImageOutputStream

internal fun decodeDiagnosticImage(bytes: ByteArray, expectedWidth: Int, expectedHeight: Int, reencode: Boolean): ByteArray {
    try {
        ByteArrayInputStream(bytes).use { input ->
            MemoryCacheImageInputStream(input).use { stream ->
                val readers = ImageIO.getImageReaders(stream)
                if (!readers.hasNext()) diagnosticError(HttpStatus.UNPROCESSABLE_ENTITY, "Invalid JPEG")
                val reader = readers.next()
                try {
                    reader.input = stream
                    var warning = false
                    reader.addIIOReadWarningListener { _, _ -> warning = true }
                    val width = reader.getWidth(0)
                    val height = reader.getHeight(0)
                    val boundedSides = width in 1..4096 && height in 1..4096
                    val boundedPixels = width.toLong() * height <= 4_194_304
                    val safeSize = boundedSides && boundedPixels
                    val matchesRoi = width == expectedWidth && height == expectedHeight
                    if (!reader.formatName.equals("JPEG", true) || !safeSize || !matchesRoi) {
                        diagnosticError(HttpStatus.UNPROCESSABLE_ENTITY, "Invalid JPEG dimensions or ROI")
                    }
                    val decoded = reader.read(0) ?: diagnosticError(HttpStatus.UNPROCESSABLE_ENTITY, "Invalid JPEG pixels")
                    if (warning) diagnosticError(HttpStatus.UNPROCESSABLE_ENTITY, "Damaged JPEG pixels")
                    if (!reencode) return bytes
                    val pixels = BufferedImage(width, height, BufferedImage.TYPE_INT_RGB)
                    pixels.createGraphics().let { graphics ->
                        try {
                            graphics.drawImage(decoded, 0, 0, null)
                        } finally {
                            graphics.dispose()
                        }
                    }
                    return ByteArrayOutputStream().use { output ->
                        MemoryCacheImageOutputStream(output).use { imageOutput ->
                            if (!ImageIO.write(pixels, "jpeg", imageOutput)) {
                                diagnosticError(HttpStatus.SERVICE_UNAVAILABLE, "JPEG encoder unavailable")
                            }
                        }
                        output.toByteArray()
                    }
                } finally {
                    reader.dispose()
                }
            }
        }
    } catch (error: org.springframework.web.server.ResponseStatusException) {
        throw error
    } catch (_: Exception) {
        diagnosticError(HttpStatus.UNPROCESSABLE_ENTITY, "Invalid JPEG pixels")
    }
}
