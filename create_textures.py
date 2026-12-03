import struct
import zlib

def create_png(filename, width, height, color_r, color_g, color_b):
    # PNG signature
    png_signature = b'\x89PNG\r\n\x1a\n'
    
    # IHDR chunk
    ihdr_data = struct.pack('>IIBBBBB', width, height, 8, 2, 0, 0, 0)
    ihdr_crc = zlib.crc32(b'IHDR' + ihdr_data) & 0xffffffff
    ihdr_chunk = struct.pack('>I', len(ihdr_data)) + b'IHDR' + ihdr_data + struct.pack('>I', ihdr_crc)
    
    # IDAT chunk - simple solid color image
    raw_data = bytearray()
    for y in range(height):
        raw_data.append(0)  # filter type 0 (none)
        for x in range(width):
            raw_data.extend([color_r, color_g, color_b])
    
    compressed = zlib.compress(bytes(raw_data))
    idat_crc = zlib.crc32(b'IDAT' + compressed) & 0xffffffff
    idat_chunk = struct.pack('>I', len(compressed)) + b'IDAT' + compressed + struct.pack('>I', idat_crc)
    
    # IEND chunk
    iend_crc = zlib.crc32(b'IEND') & 0xffffffff
    iend_chunk = struct.pack('>I', 0) + b'IEND' + struct.pack('>I', iend_crc)
    
    with open(filename, 'wb') as f:
        f.write(png_signature)
        f.write(ihdr_chunk)
        f.write(idat_chunk)
        f.write(iend_chunk)

# Create test textures
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\floor.png', 256, 256, 139, 119, 101)      # Brown floor
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\ceiling.png', 256, 256, 100, 100, 120)    # Gray ceiling
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\wall_north.png', 256, 256, 150, 140, 120) # Tan wall
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\wall_south.png', 256, 256, 140, 130, 110) # Tan wall
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\wall_east.png', 256, 256, 160, 150, 130)  # Tan wall
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\wall_west.png', 256, 256, 150, 140, 120)  # Tan wall
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\box_top.png', 128, 128, 100, 150, 100)    # Green box top
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\box_side.png', 128, 128, 80, 130, 80)     # Green box side
create_png(r'C:\Users\A\Proyectos\Openstrike\assets\textures\ramp.png', 256, 256, 120, 100, 80)        # Ramp
print('Test textures created!')