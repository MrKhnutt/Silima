/**
 * @file Animated SVG background for the student controller.
 * Loads the generated background asset manifest and builds a repeating grid large enough to
 * cover the rotated viewport. The host page supplies the grid and its CSS custom properties.
 */

const bgPath = "/media/background/";

// The build script supplies the list of SVG paths; a valid manifest with a files array is
// required.
const manifest = await fetch(`${bgPath}manifest.json`)
    .then(response => response.json())
    .catch(error => {
        console.error(error);
        return [];
    });
const icons = manifest.files.sort(() => 0 <= Math.random() - 0.5);

// Choose a roughly square repeat pattern from the asset list.
const patternCols = Math.ceil(Math.sqrt(icons.length));
const patternRows = Math.ceil(icons.length / patternCols);

const rotation = Math.random() * 360;

const grid = document.querySelector(".icon-grid");

/**
 * Rebuilds the decorative icon grid using the current viewport and CSS tile size.
 * Repeated tiles share an initial rotation for each image within this build. CSS handles the
 * animation; rebuilding replaces the existing grid in one DOM operation.
 * @returns {Promise<void>}
 */
async function buildGrid() {
    const tileSize = parseFloat(
        getComputedStyle(grid).getPropertyValue("--tile-size")
    );

    const patternWidth = patternCols * tileSize;
    const patternHeight = patternRows * tileSize;
    
    // Account for the grid being rotated.
    const size = Math.hypot(window.innerWidth, window.innerHeight);
    const scrollSpeed = 10 * Math.hypot(patternCols, patternRows) / Math.SQRT2;

    // Allow enough extra tiles for the scrolling pattern to remain covered.
    const width = size + 2 * patternWidth;
    const height = size + 2 * patternHeight;

    const columns = Math.ceil((width + patternWidth) / tileSize);
    const rows = Math.ceil(height / tileSize);

    // set bounds
    grid.style.width = `${width}px`;
    grid.style.height = `${height}px`;
    
    grid.style.setProperty("--pattern-width", `${patternWidth}px`);
    grid.style.setProperty("--pattern-height", `${patternHeight}px`);
    grid.style.setProperty("--scroll-speed", `${scrollSpeed}s`);
    document.querySelector(".grid-angle")
        .style.setProperty("--rotation", `${rotation}deg`);

    // create grid
    const fragment = document.createDocumentFragment();
    // Reuse an image's random rotation within this rebuild, including repeated tiles.
    let rotationMap = new Map();    // effectivly seeding rotation

    for (let y = 0; y < rows; y++) {
        const row = document.createElement("div");
        row.className = "icon-row";

        for (let x = 0; x < columns; x++) {
            const icon = document.createElement("div");
            icon.className = "icon";

            const img = document.createElement("img");
            // img.src = bgPath + icons[x % icons.length];
            // img.src = bgPath + icons[(y % 2) * 2 + (x % 2)];
            img.src = bgPath + icons[
                ((y % patternRows) * patternCols + (x % patternCols))
                % icons.length
            ];
            img.alt = "";

            // set the initial rotation vector for randomized icons
            if (!rotationMap.has(img.src) && img.src != undefined) { 
                rotationMap.set(img.src, Math.random() * 360); 
                // console.log(img.src, ":", rotationMap.get(img.src));
            }

            img.style.setProperty(
                "--initial-rotation",
                `${rotationMap.get(img.src)}deg`
            );

            icon.appendChild(img);
            row.appendChild(icon);
        }

        fragment.appendChild(row);
    }

    grid.replaceChildren(fragment);
}

/**
 * Sets the target's background to the opposite hue of the source's computed background color
 * while retaining saturation, lightness, and alpha.
 * @param {HTMLElement} source - Element whose color is read.
 * @param {HTMLElement} [target=source] - Element to recolor.
 */
function complementaryColor(source, target = source) {
    const color = getComputedStyle(source).backgroundColor;

    target.style.backgroundColor = `hsl(from ${color} calc(h + 180) s l / alpha)`;
    // console.log(target.style.backgroundColor)
}

/**
 * Randomizes the hue of an element's existing background color.
 * @param {HTMLElement} target - Element to recolor.
 */
function initialColor(target) {
    const color = getComputedStyle(target).backgroundColor;

    target.style.backgroundColor = `hsl(from ${color} calc(h + ${Math.random() * 360}) s l / alpha)`;
}

// Initialize the background hue and derive the menu bar's complementary hue.
initialColor(
    document.querySelector(".animated-background"),
);
complementaryColor(
    document.querySelector(".animated-background"),
    document.querySelector(".menubar")
);

buildGrid();
// Recalculate the grid dimensions when the viewport changes.
window.addEventListener("resize", buildGrid);