// The guide is usable without clipboard access or a secure connection.
for (const code of document.querySelectorAll("pre code")) {
  const block = code.parentElement;
  const copy = document.createElement("button");
  copy.type = "button";
  copy.className = "copy";
  copy.textContent = "Copy";
  let reset;
  copy.addEventListener("click", async () => {
    try {
      await navigator.clipboard.writeText(code.textContent);
      copy.textContent = "Copied!";
    } catch {
      const selection = getSelection();
      selection.selectAllChildren(code);
      copy.textContent = "Selected";
    }
    clearTimeout(reset);
    reset = setTimeout(() => { copy.textContent = "Copy"; }, 1800);
  });
  const shell = document.createElement("div");
  shell.className = "code-block";
  block.replaceWith(shell);
  shell.append(block, copy);
}

const lightbox = document.querySelector("#lightbox");
if (lightbox && lightbox.showModal) {
  const photos = [...document.querySelectorAll(".wallpapers figure > a")];
  const image = lightbox.querySelector("img");
  const download = lightbox.querySelector("[download]");
  const title = lightbox.querySelector("h2");
  let current = 0;

  function show(index) {
    current = (index + photos.length) % photos.length;
    const link = photos[current];
    image.src = download.href = link.href;
    title.textContent = image.alt = link.nextElementSibling.textContent.trim();
  }

  photos.forEach((link, index) => {
    link.addEventListener("click", event => {
      if (event.ctrlKey || event.metaKey || event.altKey || event.shiftKey) return;
      event.preventDefault();
      show(index);
      lightbox.showModal();
    });
  });
  lightbox.querySelector(".previous").addEventListener("click", () => show(current - 1));
  lightbox.querySelector(".next").addEventListener("click", () => show(current + 1));
  lightbox.addEventListener("keydown", event => {
    if (event.key === "ArrowLeft") show(current - 1);
    if (event.key === "ArrowRight") show(current + 1);
  });
  lightbox.addEventListener("click", event => {
    if (event.target === lightbox) lightbox.close();
  });
}
